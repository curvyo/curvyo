//! The loop that owns a controller's byte stream (`specs/0173` criterion 11, adrs NT1): it opens
//! the stream, retries while that fails, reads, hands the bytes to the hub, writes what the hub
//! answers and, when the stream fails, has the hub lose the controller and tries the safety
//! bytes once. The stream is a serial port or a TCP socket; each is its own module.

use std::io::{ErrorKind as IoKind, Read, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use curvyo_connector_core::DeviceKey;

use crate::claims::Claim;
use crate::grbl::Timing;
use crate::grbl::controller::SAFETY;
use crate::hub::{
    DuetSettings, Hub, LinuxcncSettings, SmoothieLink, SmoothieSettings, TcpSettings, guarded,
};

#[cfg(feature = "serial")]
use crate::hub::SerialSettings;

/// How long a read waits for bytes: how often the thread turns.
pub(crate) const READ_TIMEOUT: Duration = Duration::from_millis(10);

/// A controller's byte stream. The serial port and the TCP socket are its two implementations;
/// Rust has no `dyn Read + Write`, hence the trait.
pub(crate) trait LinkStream: Read + Write + Send {}

impl<T: Read + Write + Send> LinkStream for T {}

/// The app's words and the terminal's line for a stream that would not open (UX notes 4, 10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenProblem {
    /// For `Status.detail`.
    pub detail: String,
    /// For the terminal.
    pub notice: String,
}

/// Which stream the thread opens. Another transport is one more module and one more arm.
pub(crate) enum Endpoint {
    /// A serial port (GRBL or an HPGL cutter).
    #[cfg(feature = "serial")]
    Serial(SerialSettings),
    /// A TCP socket to a GRBL machine.
    Tcp(TcpSettings),
    /// A `linuxcncrsh` socket; the controller exists already, the link only speaks for it.
    Linuxcnc(LinuxcncSettings),
    /// A Smoothieware console, over a serial port or a socket; as `LinuxCNC`, the controller
    /// exists already.
    Smoothie(SmoothieSettings),
    /// A Duet's web interface; as `LinuxCNC`, the controller exists already.
    Duet(DuetSettings),
}

impl Endpoint {
    /// The name the hub knows the link by: the port path, or `host:port`.
    fn name(&self) -> String {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => serial.port.clone(),
            Self::Tcp(tcp) => tcp.link_name(),
            Self::Linuxcnc(l) => l.tcp.link_name(),
            Self::Smoothie(s) => s.link_name(),
            Self::Duet(d) => d.tcp.link_name(),
        }
    }

    fn timing(&self) -> Timing {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => serial.timing,
            Self::Tcp(tcp) => tcp.timing,
            Self::Linuxcnc(l) => l.tcp.timing,
            Self::Smoothie(s) => match &s.link {
                SmoothieLink::Serial(serial) => serial.timing,
                SmoothieLink::Tcp(tcp) => tcp.timing,
            },
            Self::Duet(d) => d.tcp.timing,
        }
    }

    /// How the terminal calls the link in "Trying ... again".
    fn called(&self) -> String {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => serial.port.clone(),
            Self::Tcp(_) => "the network machine".to_owned(),
            Self::Linuxcnc(_) => "LinuxCNC".to_owned(),
            Self::Smoothie(_) => "Smoothieware".to_owned(),
            Self::Duet(_) => "the Duet".to_owned(),
        }
    }

    /// GRBL has a reset byte for a lost link; an HPGL cutter has none every model takes.
    fn has_safety_byte(&self) -> bool {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => serial.cutter.is_none(),
            Self::Tcp(_) => true,
            // No GRBL reset byte into `linuxcncrsh`: nothing is written to a lost link (S10a-C9).
            // The same for Smoothieware and the Duet: GRBL's reset byte is not theirs to take.
            Self::Linuxcnc(_) | Self::Smoothie(_) | Self::Duet(_) => false,
        }
    }

    /// What the link opens, as the connector's machines share it.
    fn device(&self) -> DeviceKey {
        let net = |tcp: &TcpSettings| DeviceKey::net(&tcp.host, u32::from(tcp.port));
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => DeviceKey::Serial(serial.port.clone()),
            Self::Tcp(tcp) => net(tcp),
            Self::Linuxcnc(l) => net(&l.tcp),
            Self::Smoothie(s) => match &s.link {
                SmoothieLink::Serial(serial) => DeviceKey::Serial(serial.port.clone()),
                SmoothieLink::Tcp(tcp) => net(tcp),
            },
            Self::Duet(d) => net(&d.tcp),
        }
    }

    fn open(&self) -> Result<Box<dyn LinkStream>, OpenProblem> {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => crate::serial_link::open(serial),
            Self::Tcp(tcp) => crate::tcp_link::open(tcp),
            Self::Linuxcnc(l) => crate::tcp_link::open(&l.tcp),
            Self::Smoothie(s) => match &s.link {
                #[cfg(feature = "serial")]
                SmoothieLink::Serial(serial) => crate::serial_link::open(serial),
                #[cfg(not(feature = "serial"))]
                SmoothieLink::Serial(serial) => Err(OpenProblem {
                    detail: "This build has no serial ports".to_owned(),
                    notice: format!("{}: this build has no serial ports", serial.port),
                }),
                SmoothieLink::Tcp(tcp) => crate::tcp_link::open(tcp),
            },
            Self::Duet(d) => crate::tcp_link::open(&d.tcp),
        }
    }

    /// The stream opened: the hub gets its controller.
    fn attach(&self, hub: &Hub, now: Instant) {
        match self {
            #[cfg(feature = "serial")]
            Self::Serial(serial) => hub.attach_serial(serial, now),
            Self::Tcp(tcp) => hub.attach_tcp(tcp, now),
            Self::Linuxcnc(l) => hub.attach_linked(&l.tcp.link_name(), now),
            Self::Smoothie(s) => hub.attach_linked(&s.link_name(), now),
            Self::Duet(d) => hub.attach_linked(&d.tcp.link_name(), now),
        }
    }
}

struct Link {
    endpoint: Endpoint,
    hub: Arc<Hub>,
    stream: Option<Box<dyn LinkStream>>,
    /// The device is this machine's from just before it opens until its link ends.
    claim: Option<Claim>,
    next_try: Instant,
    last_problem: Option<String>,
    said_retry: bool,
    /// When `halcmd` may be asked again (a `LinuxCNC` job runs).
    next_pin: Instant,
}

impl Link {
    fn try_open(&mut self, now: Instant) {
        if now < self.next_try {
            std::thread::sleep(READ_TIMEOUT.min(self.next_try - now));
            return;
        }
        if !self.hub.may_open(now) {
            std::thread::sleep(READ_TIMEOUT);
            return;
        }
        let name = self.endpoint.name();
        // Taken anew at each try, as the name may lead to another device by now, and kept
        // between them: no other machine gets hold of it while this link is down.
        self.claim = None;
        let opened = match self.hub.claim(self.endpoint.device()) {
            Ok(claim) => {
                self.claim = Some(claim);
                self.endpoint.open()
            }
            Err(by) => Err(OpenProblem {
                detail: format!("Used by {by}"),
                notice: format!("{name}: used by {by}"),
            }),
        };
        // The pace counts from the end of the attempt: a connect that took its 5 s is not
        // followed at once by the next.
        let retry = self.endpoint.timing().retry;
        self.next_try = Instant::now() + retry;
        match opened {
            Ok(stream) => {
                self.last_problem = None;
                self.said_retry = false;
                self.endpoint.attach(&self.hub, now);
                self.stream = Some(stream);
            }
            Err(problem) => {
                self.hub.open_failed(&name, problem.detail, now);
                if self.last_problem.as_ref() != Some(&problem.notice) {
                    self.hub.notice(problem.notice.clone());
                    self.last_problem = Some(problem.notice);
                }
                if !self.said_retry {
                    let secs = retry.as_secs_f64();
                    let called = self.endpoint.called();
                    self.hub
                        .notice(format!("Trying {called} again every {secs} s"));
                    self.said_retry = true;
                }
            }
        }
    }

    /// The stream failed: the hub loses the controller, the safety bytes are tried once.
    fn fail(&mut self, error: &std::io::Error, now: Instant) {
        self.hub.lose(
            &self.endpoint.name(),
            format!("Lost the controller: {error}"),
            now,
        );
        if let Some(mut stream) = self.stream.take()
            && self.endpoint.has_safety_byte()
        {
            let _ = stream.write_all(SAFETY);
        }
        self.next_try = now + self.endpoint.timing().retry;
    }

    fn turn(&mut self, buf: &mut [u8]) {
        let Some(stream) = self.stream.as_mut() else {
            self.try_open(Instant::now());
            return;
        };
        let read = match stream.read(buf) {
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    IoKind::TimedOut | IoKind::WouldBlock | IoKind::Interrupted
                ) =>
            {
                0
            }
            Err(e) if e.kind() == IoKind::ConnectionAborted && self.reopens_at_once() => {
                // The Duet's web port closed after an answer: no loss, no notice, no wait.
                self.stream = None;
                self.next_try = Instant::now();
                return;
            }
            Err(e) => return self.fail(&e, Instant::now()),
        };
        let now = Instant::now();
        let exchange = self.hub.exchange(&buf[..read], now);
        if !exchange.write.is_empty()
            && let Err(e) = stream
                .write_all(&exchange.write)
                .and_then(|()| stream.flush())
        {
            return self.fail(&e, now);
        }
        if exchange.close {
            self.stream = None;
            self.next_try = now + self.endpoint.timing().retry;
        }
        self.read_pin();
    }

    /// One turn that survives a panic: the stream lives outside it, so the machine's stop
    /// still goes out before the port closes.
    fn guarded_turn(&mut self, buf: &mut [u8]) {
        if guarded(|| self.turn(buf)).is_some() {
            return;
        }
        let now = Instant::now();
        let stop = self.hub.thread_failed(now);
        if let Some(mut stream) = self.stream.take() {
            let _ = stream.write_all(&stop).and_then(|()| stream.flush());
        }
        self.next_try = now + self.endpoint.timing().retry;
    }

    /// Whether the end of the stream costs the Duet nothing (`Controller::board_closed`).
    fn reopens_at_once(&self) -> bool {
        matches!(self.endpoint, Endpoint::Duet(_)) && self.hub.board_closed(&self.endpoint.name())
    }

    /// While a `LinuxCNC` job runs, `halcmd getp` is asked on this thread, outside the hub's lock.
    fn read_pin(&mut self) {
        if !matches!(self.endpoint, Endpoint::Linuxcnc(_))
            || Instant::now() < self.next_pin
            || !self.hub.wants_pin()
        {
            return;
        }
        let value = crate::linuxcnc::pin::read(
            "halcmd",
            crate::linuxcnc::pin::TOOL_CHANGE,
            crate::linuxcnc::pin::TIMEOUT,
        );
        let now = Instant::now();
        self.next_pin = now + crate::linuxcnc::pin::EVERY;
        self.hub.pin_sample(value, now);
    }
}

/// Starts the thread that owns the stream of `endpoint` until `shutdown` is set.
#[must_use]
pub(crate) fn spawn(
    endpoint: Endpoint,
    hub: Arc<Hub>,
    shutdown: Arc<AtomicBool>,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut link = Link {
            endpoint,
            hub,
            stream: None,
            claim: None,
            next_try: Instant::now(),
            last_problem: None,
            said_retry: false,
            next_pin: Instant::now(),
        };
        let mut buf = [0_u8; 1024];
        while !shutdown.load(Ordering::Relaxed) {
            link.guarded_turn(&mut buf);
        }
        if let Some(mut stream) = link.stream.take() {
            let _ = stream.flush();
        }
    })
}

#[cfg(test)]
mod tests;
