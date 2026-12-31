//! The hub's side of its controller link (addendum D14).

use std::sync::mpsc::Sender;
use std::time::Instant;

use curvyo_connector_core::{Event, LogLevel, Machine, Options, StartRule, State};

use curvyo_connector_core::ControllerConfig;

use super::failed::guarded;
use super::{ControllerChoice, Exchange, Hub, Inner, SerialSettings, TcpSettings, UsbSettings};
use crate::controller::Controller;
use crate::duet::DuetController;
use crate::fake_controller::FakeController;
use crate::gpgl::GpglController;
use crate::grbl::GrblController;
use crate::hpgl::HpglController;
use crate::linuxcnc::LinuxcncController;
use crate::smoothie::SmoothieController;

/// The machine for a controller choice: a serial controller confirms Pause, Resume and Stop.
pub(super) fn machine_for(
    choice: &ControllerChoice,
    start_rule: StartRule,
    require_home: bool,
) -> Machine {
    use curvyo_connector_core::{Dialect, JobMode};
    let options = Options { start_rule };
    let mut machine = match choice {
        ControllerChoice::Serial(serial) => {
            let machine = Machine::confirming(options);
            match (serial.cutter, serial.spindle) {
                (Some(_), _) => machine.speaking(Dialect::Hpgl, None),
                (None, true) => machine.speaking(Dialect::Gcode, Some(JobMode::Spindle)),
                (None, false) => machine,
            }
        }
        ControllerChoice::Tcp(tcp) if tcp.spindle => {
            Machine::confirming(options).speaking(Dialect::Gcode, Some(JobMode::Spindle))
        }
        ControllerChoice::Tcp(_) => Machine::confirming(options),
        ControllerChoice::Linuxcnc(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::LinuxCnc),
        ControllerChoice::Smoothie(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::Smoothie),
        ControllerChoice::Duet(_) => Machine::confirming(options)
            .speaking(Dialect::Gcode, Some(JobMode::Spindle))
            .of_family(curvyo_connector_core::canonical::Family::Duet),
        ControllerChoice::Usb(_) => Machine::confirming(options).speaking(Dialect::Gpgl, None),
        ControllerChoice::Fake(fake) if fake.spindle => {
            Machine::new(options).speaking(Dialect::Gcode, Some(JobMode::Spindle))
        }
        _ => Machine::new(options),
    };
    machine.set_require_home(require_home);
    machine
}

impl Hub {
    /// Lets the controller run up to `now` with nothing read (the fake controller's pace).
    pub fn tick(&self, now: Instant) {
        let mut inner = self.lock();
        self.turn(&mut inner, &[], now);
    }

    /// One turn of the serial thread: `read` from the port; what to write and whether to close.
    pub fn exchange(&self, read: &[u8], now: Instant) -> Exchange {
        let mut inner = self.lock();
        let mut close = self.turn(&mut inner, read, now);
        if let Some(stop) = inner.failure.close.take() {
            inner.pending_write = stop;
            close = true;
        }
        Exchange {
            write: std::mem::take(&mut inner.pending_write),
            close,
        }
    }

    /// Runs the controller once; true when it gave the link up.
    pub(super) fn turn(&self, inner: &mut Inner, read: &[u8], now: Instant) -> bool {
        let at = self.at(now);
        self.revive(inner, now);
        if let Some(next) = self.take_held_next(inner) {
            self.apply(inner, next, now, &mut Vec::new());
        }
        let Some(controller) = inner.controller.as_mut() else {
            // a lost link still owes the hooks their `end` and safe value
            self.addons_turn(inner, now);
            return false;
        };
        let Some(advance) = guarded(|| controller.advance(read, at)) else {
            self.controller_failed(inner, now);
            self.addons_turn(inner, now);
            return true;
        };
        inner.pending_write.extend_from_slice(&advance.write);
        let streaming = matches!(inner.machine.state(), State::Running | State::Paused);
        if inner.notices.level() == LogLevel::Debug && !streaming {
            for (arrow, bytes) in [("<", read), (">", advance.write.as_slice())] {
                for line in crate::notices::exchange_lines(arrow, bytes) {
                    let _ = inner.notices.send_at(LogLevel::Debug, line);
                }
            }
        }
        for notice in advance.notices {
            let _ = inner.notices.send(notice);
        }
        Self::publish_info(inner);
        for event in advance.events {
            self.apply(inner, event, now, &mut Vec::new());
            // Nothing late of a failed controller may overwrite "Controller failed".
            if inner.failure.down {
                self.addons_turn(inner, now);
                return true;
            }
        }
        if matches!(
            inner.machine.state(),
            State::Jogging | State::Pulsing | State::Framing
        ) {
            // The dead-man of a held jog, the pulse's deadline and a looped frame's lease count
            // on the machine's clock (`specs/0118` J4, adrs P6; ADR zc4t decision 3).
            self.apply(inner, Event::Clock(at), now, &mut Vec::new());
        }
        inner.service_checkpoint(at);
        self.addons_turn(inner, now);
        let Some(notice) = advance.close else {
            if let Some(notice) = advance.reopen {
                let _ = inner.notices.send_at(LogLevel::Warn, notice);
                return true;
            }
            return false;
        };
        let _ = inner.notices.send_at(LogLevel::Warn, notice);
        self.drop_controller(inner, now);
        self.addons_turn(inner, now);
        true
    }

    fn drop_controller(&self, inner: &mut Inner, now: Instant) {
        Self::fail_read(inner);
        inner.controller = None;
        Self::publish_info(inner);
        self.apply(inner, Event::ControllerLost, now, &mut Vec::new());
    }

    /// Keeps the controller's info; the sessions tell of it with the next `Machines` (addendum C6).
    pub(super) fn publish_info(inner: &mut Inner) {
        let info = inner.controller.as_ref().and_then(|c| c.info());
        inner.info = info;
    }

    /// Sends the current `Welcome` to every subscriber.
    pub(super) fn publish_welcome(&self, inner: &mut Inner) {
        let welcome = self.common.welcome(Instant::now());
        inner
            .subscribers
            .retain(|s| s.send(welcome.clone()).is_ok());
    }

    /// The serial thread opened the port at `now`: a fresh GRBL controller identifies (G3).
    /// A serial thread that a new configuration replaced attaches nothing.
    pub fn attach_serial(&self, serial: &SerialSettings, now: Instant) {
        let mut inner = self.lock();
        if inner.serial_port.as_deref() != Some(serial.port.as_str()) {
            return;
        }
        Self::fail_read(&mut inner);
        inner.controller = Some(match serial.cutter {
            Some(flow) => Box::new(HpglController::new(&serial.port, serial.baud, flow)),
            None => Box::new(
                GrblController::new(&serial.port, serial.baud, serial.timing, self.at(now))
                    .with_spindle(serial.spindle),
            ),
        });
    }

    /// The TCP thread connected to the network machine: a fresh GRBL controller identifies, as
    /// over a serial port, and reports no baud rate. A thread that a new configuration replaced
    /// attaches nothing.
    pub fn attach_tcp(&self, tcp: &TcpSettings, now: Instant) {
        let mut inner = self.lock();
        let name = tcp.link_name();
        if inner.serial_port.as_deref() != Some(name.as_str()) {
            return;
        }
        inner.controller = Some(Box::new(
            GrblController::new(&name, 0, tcp.timing, self.at(now))
                .with_spindle(tcp.spindle)
                .on_network(),
        ));
    }

    /// The `linuxcncrsh` socket opened (`attach_linked` for `LinuxCNC`'s link name).
    pub fn attach_linuxcnc(&self, settings: &super::LinuxcncSettings) {
        self.attach_linked(&settings.tcp.link_name(), Instant::now());
    }

    /// The link of a controller that exists from the start (`LinuxCNC`, Smoothieware, Duet)
    /// named `link_name` opened: the controller speaks for it. A thread a new configuration
    /// replaced attaches nothing.
    pub fn attach_linked(&self, link_name: &str, now: Instant) {
        let mut inner = self.lock();
        if inner.serial_port.as_deref() != Some(link_name) {
            return;
        }
        let events = inner
            .controller
            .as_mut()
            .map(|c| c.link(true))
            .unwrap_or_default();
        for event in events {
            self.apply(&mut inner, event, now, &mut Vec::new());
        }
    }

    /// The USB thread claimed the cutter `device` (`vendor:product`): a GP-GL controller drives
    /// it. A thread that a new configuration replaced attaches nothing.
    pub fn attach_usb(&self, usb: &UsbSettings, device: &str) {
        let mut inner = self.lock();
        if inner.serial_port.as_deref() != Some(usb.link_name().as_str()) {
            return;
        }
        Self::fail_read(&mut inner);
        inner.controller = Some(Box::new(GpglController::new(device)));
    }

    /// The port `port` failed (read or write error): the controller is lost (G15). A port a new
    /// configuration replaced loses nothing.
    pub fn lose(&self, port: &str, notice: String, now: Instant) {
        let mut inner = self.lock();
        let file_source = inner
            .controller
            .as_ref()
            .is_some_and(|c| c.stop_only().is_some());
        if inner.serial_port.as_deref() == Some(port) && file_source {
            // LinuxCNC's settings are a file: the controller stays, only its link is gone.
            let _ = inner.notices.send_at(LogLevel::Warn, notice);
            let events = inner
                .controller
                .as_mut()
                .map(|c| c.link(false))
                .unwrap_or_default();
            inner.pending_write.clear();
            for event in events {
                self.apply(&mut inner, event, now, &mut Vec::new());
            }
            return;
        }
        if inner.serial_port.as_deref() == Some(port) && inner.controller.is_some() {
            let _ = inner.notices.send_at(LogLevel::Warn, notice);
            inner.pending_write.clear();
            let cutter = inner
                .info
                .as_ref()
                .is_some_and(|info| info.dialect != curvyo_connector_core::Dialect::Gcode);
            if cutter {
                // The job list names it (`specs/0159` criterion 100).
                Self::fail_read(&mut inner);
                inner.controller = None;
                Self::publish_info(&mut inner);
                let detail = crate::gpgl::controller::DISCONNECTED.to_owned();
                self.apply(
                    &mut inner,
                    Event::ControllerLostWith { detail },
                    now,
                    &mut Vec::new(),
                );
            } else {
                self.drop_controller(&mut inner, now);
            }
        }
    }

    /// The board ended the stream of the link `port` (a read of zero bytes): true when the
    /// controller loses nothing by it and the link is to open again at once, without a notice
    /// and without the loss of the controller's run (the Duet's web port closes after an answer).
    pub fn board_closed(&self, port: &str) -> bool {
        let mut inner = self.lock();
        inner.serial_port.as_deref() == Some(port)
            && inner.controller.as_mut().is_some_and(|c| c.board_closed())
    }

    /// The port `port` could not be opened: why, for the app (G2, G3).
    pub fn open_failed(&self, port: &str, detail: String, now: Instant) {
        let mut inner = self.lock();
        if inner.serial_port.as_deref() != Some(port) {
            return;
        }
        if inner
            .controller
            .as_ref()
            .is_some_and(|c| c.stop_only().is_some())
        {
            // The settings of a file source stand without the link; the machine stays Idle.
            return;
        }
        self.apply(
            &mut inner,
            Event::NoControllerDetail { detail },
            now,
            &mut Vec::new(),
        );
    }

    /// Where controller changes go: the thread that owns the controller's thread.
    pub fn set_supervisor(&self, supervisor: Sender<ControllerConfig>) {
        self.lock().supervisor = Some(supervisor);
    }

    /// The machine starts afresh with the controller of `choice` under `rule`.
    pub(super) fn rebuild(&self, inner: &mut Inner, choice: &ControllerChoice, rule: StartRule) {
        let kept = inner.machine.take_list();
        let require_home = inner.setup.as_ref().is_some_and(|m| m.require_home);
        inner.machine = machine_for(choice, rule, require_home);
        if inner.machine.require_home_is_inert() {
            // a configured safety rule is never dropped without a word
            let name = curvyo_connector_core::canonical::row(inner.machine.family()).name;
            let _ = inner.notices.send_at(
                LogLevel::Warn,
                format!("require_home: {name} reports no homed state, so the rule is not applied"),
            );
        }
        inner.machine.restore(kept);
        // A fresh machine knows nothing of the stored file: a newer one still holds it.
        inner.machine_config.tell(&mut inner.machine);
        Self::tell_machine_addons(inner);
        Self::fail_read(inner);
        inner.failure.replace(choice.clone());
        inner.controller = controller_of(choice, &self.machine.path);
        inner.serial_port = serial_port_of(choice);
        inner.pending_write.clear();
        inner.job_name.clear();
        if let Some(controller) = inner.controller.as_ref() {
            for event in controller.attach_events() {
                inner.machine.handle(event);
            }
            inner.machine.handle(Event::ControllerConnected);
        }
        inner.info = inner.controller.as_ref().and_then(|c| c.info());
        self.publish_welcome(inner);
        let status = inner.machine.status();
        inner.subscribers.retain(|s| s.send(status.clone()).is_ok());
    }

    /// Gives the hub a controller test double (addendum D16).
    #[cfg(test)]
    pub(crate) fn set_test_controller(&self, controller: Box<dyn crate::controller::Controller>) {
        let mut inner = self.lock();
        Self::fail_read(&mut inner);
        inner.controller = Some(controller);
        inner.machine.handle(Event::ControllerConnected);
    }
}

pub(super) fn serial_port_of(choice: &ControllerChoice) -> Option<String> {
    match choice {
        ControllerChoice::Serial(serial) => Some(serial.port.clone()),
        ControllerChoice::Tcp(tcp) => Some(tcp.link_name()),
        ControllerChoice::Usb(usb) => Some(usb.link_name()),
        ControllerChoice::Linuxcnc(l) => Some(l.tcp.link_name()),
        ControllerChoice::Smoothie(s) => Some(s.link_name()),
        ControllerChoice::Duet(d) => Some(d.tcp.link_name()),
        _ => None,
    }
}

/// The controller a choice has from the start: the fake one, and `LinuxCNC`'s, whose settings
/// need no link. The others appear when their link opens.
pub(super) fn controller_of(
    choice: &ControllerChoice,
    machine_dir: &std::path::Path,
) -> Option<Box<dyn Controller>> {
    match choice {
        ControllerChoice::Fake(f) => Some(Box::new(
            FakeController::new(f.lines_per_second, f.alarm_at_line).with_spindle(f.spindle),
        )),
        ControllerChoice::Linuxcnc(l) => Some(Box::new(
            LinuxcncController::new(
                &l.tcp.link_name(),
                l.ini.as_ref().map(|ini| {
                    crate::settings_file::IniStore::new(
                        Box::new(crate::settings_file::RealFs),
                        ini.clone(),
                        crate::linuxcnc::backup_dir(machine_dir),
                    )
                }),
                crate::linuxcnc::utc_stamp(),
            )
            .with_runs(
                machine_dir.join("linuxcnc"),
                Box::new(crate::settings_file::RealFs),
            ),
        )),
        ControllerChoice::Smoothie(s) => Some(Box::new(SmoothieController::new(
            &s.link_name(),
            &s.config_file,
            Box::new(crate::settings_file::RealFs),
            crate::file_settings::backup_dir(machine_dir),
            crate::file_settings::utc_stamp(),
        ))),
        ControllerChoice::Duet(d) => Some(Box::new(DuetController::new(
            &d.tcp.link_name(),
            &d.tcp.host,
            d.config_g.as_ref().map(|path| {
                crate::settings_file::IniStore::for_source(
                    curvyo_connector_core::SettingsSource::DuetConfigG,
                    Box::new(crate::settings_file::RealFs),
                    path.clone(),
                    crate::file_settings::backup_dir(machine_dir),
                )
            }),
            crate::file_settings::utc_stamp(),
        ))),
        _ => None,
    }
}
