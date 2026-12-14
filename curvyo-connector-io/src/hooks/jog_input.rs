//! The input hook `jog-input` (`specs/3q0n` S6, ADR 2sak decision 7): reads a jog dial, a button
//! box or a D-pad from a Linux input device with plain `std` (no `ioctl`, no grab, no `unsafe`),
//! and sends the jogs it means to the connector as a client with its own token. The program is
//! `curvyo-connector-server`'s `curvyo-hook-jog-input`; this is its logic.
//!
//! Exit codes: 0 the connector ended stdin, 2 bad environment, 3 no connection to the connector,
//! 4 the device is gone (or none was found), 5 the connection was lost.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    ClientKind, DialMap, InputEvent, JogIntent, Layout, Message, decode_input_event, is_dial,
};

use crate::client::{CONNECT_TIMEOUT, Connection, open_paired_as};
use crate::frames::Frame;
use crate::spki::SpkiHash;
use crate::token::Token;

/// Bad environment.
pub const EXIT_BAD_INPUT: u8 = 2;
/// No connection to the connector.
pub const EXIT_NO_CONNECTOR: u8 = 3;
/// The device is gone, or none was found.
pub const EXIT_DEVICE_GONE: u8 = 4;
/// The connection to the connector was lost.
pub const EXIT_CONNECTION_LOST: u8 = 5;

/// How often a held jog is kept alive (the dead man is 300 ms).
const KEEP_EVERY: Duration = Duration::from_millis(100);
/// How often the connection is looked at.
const LOOK_EVERY: Duration = Duration::from_millis(100);
/// How long one turn of the loop waits for the device.
const TURN: Duration = Duration::from_millis(10);

/// What the connector gave the hook.
#[derive(Debug, Clone)]
pub struct Params {
    /// `ip:port` of the connector.
    pub connector: String,
    /// The connector's key.
    pub pin: SpkiHash,
    /// The index of the first jog step.
    pub first_step: u64,
    /// The device file to read instead of scanning (the stand-in of the tests).
    pub device: Option<PathBuf>,
}

/// The parameters from the environment variables `var` reads and the optional device argument.
///
/// # Errors
/// The sentence for stderr.
pub fn params(
    var: impl Fn(&str) -> Option<String>,
    device: Option<PathBuf>,
) -> Result<Params, String> {
    let need = |name: &str| var(name).ok_or_else(|| format!("{name} is not set"));
    if need("CURVYO_HOOK_KIND")? != "input" {
        return Err("CURVYO_HOOK_KIND is not input".to_owned());
    }
    let pin = need("CURVYO_CONNECTOR_PIN")?;
    let first_step = match need("CURVYO_ARGS")?.split_whitespace().next() {
        Some(word) => word
            .parse()
            .map_err(|_| format!("CURVYO_ARGS: {word:?} is not a number"))?,
        None => 2,
    };
    Ok(Params {
        connector: need("CURVYO_CONNECTOR")?,
        pin: SpkiHash::from_hex(&pin).ok_or("CURVYO_CONNECTOR_PIN is not a key hash")?,
        first_step,
        device,
    })
}

/// The input device to read: a gamepad under `<dev>/by-id/*-event-joystick`, else a dial
/// (`REL_DIAL`, no `REL_X`) among `<sysfs>/event*`, as `<dev>/<event>`. `None` when nothing is
/// plugged in.
#[must_use]
pub fn find_device(sysfs: &Path, dev: &Path) -> Option<PathBuf> {
    let by_id = std::fs::read_dir(dev.join("by-id")).ok();
    let mut pads: Vec<PathBuf> = by_id
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().ends_with("-event-joystick"))
        })
        .collect();
    pads.sort();
    if let Some(pad) = pads.into_iter().next() {
        return Some(pad);
    }
    let mut dials: Vec<PathBuf> = std::fs::read_dir(sysfs)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .filter(|e| {
            std::fs::read_to_string(e.path().join("device/capabilities/rel"))
                .is_ok_and(|text| is_dial(&text))
        })
        .map(|e| dev.join(e.file_name()))
        .collect();
    dials.sort();
    dials.into_iter().next()
}

/// What the helper threads tell the loop.
enum Reading {
    Event(InputEvent),
    DeviceGone,
    StdinClosed,
}

/// Reads records from `device` until it ends; unplugging (`ENODEV`) and the end of a file both
/// count as the device being gone.
fn read_device(device: &Path, layout: Layout, tx: &SyncSender<Reading>) {
    let gone = || {
        let _ = tx.send(Reading::DeviceGone);
    };
    let Ok(mut file) = File::open(device) else {
        gone();
        return;
    };
    let mut record = vec![0_u8; layout.size()];
    while file.read_exact(&mut record).is_ok() {
        if let Some(event) = decode_input_event(layout, &record)
            && tx.send(Reading::Event(event)).is_err()
        {
            return;
        }
    }
    gone();
}

/// The message a jog intent is on the wire.
fn message_of(intent: JogIntent) -> Message {
    match intent {
        JogIntent::Step {
            axis,
            direction,
            step,
        } => Message::Jog {
            axis,
            direction,
            step,
            hold: false,
        },
        JogIntent::Hold {
            axis,
            direction,
            step,
        } => Message::Jog {
            axis,
            direction,
            step,
            hold: true,
        },
        JogIntent::Release => Message::JogStop,
    }
}

/// Runs the hook: connects with `token`, reads the device and sends jogs while the connector says
/// it is armed, until the device goes, the connector ends `stdin` or the connection breaks.
/// Returns the exit code.
pub fn run(
    params: &Params,
    token: &Token,
    stdin: impl Read + Send + 'static,
    find: impl Fn() -> Option<PathBuf>,
) -> u8 {
    let Some(device) = params.device.clone().or_else(find) else {
        return EXIT_DEVICE_GONE;
    };
    // Nothing waits in the channel: the reader hands an event over only when the loop took the
    // one before, so what was read has been handled (the tests rely on it).
    let (tx, rx) = sync_channel(0);
    let watch = tx.clone();
    thread::spawn(move || {
        let mut stdin = stdin;
        let mut sink = [0_u8; 256];
        while stdin.read(&mut sink).is_ok_and(|n| n > 0) {}
        let _ = watch.send(Reading::StdinClosed);
    });
    let Ok((mut connection, status)) = open_paired_as(
        ClientKind::Hook,
        &params.connector,
        params.pin,
        token,
        CONNECT_TIMEOUT,
    ) else {
        return EXIT_NO_CONNECTOR;
    };
    thread::spawn(move || read_device(&device, Layout::NATIVE, &tx));
    let code = serve(params, &mut connection, &status, &rx);
    connection.close();
    code
}

fn armed_in(message: &Message) -> Option<bool> {
    match message {
        Message::Status { hook_armed, .. } => Some(*hook_armed),
        _ => None,
    }
}

fn serve(
    params: &Params,
    connection: &mut Connection,
    first: &Message,
    rx: &Receiver<Reading>,
) -> u8 {
    let mut map = DialMap::new(params.first_step);
    let mut armed = armed_in(first).unwrap_or(false);
    let mut last_keep = Instant::now();
    let mut last_look = Instant::now();
    loop {
        match rx.recv_timeout(TURN) {
            Ok(Reading::Event(event)) => {
                for intent in map.on_event(event) {
                    if armed && connection.send(&message_of(intent)).is_err() {
                        return EXIT_CONNECTION_LOST;
                    }
                }
                if !armed {
                    map.forget_hold();
                }
            }
            Ok(Reading::DeviceGone) => return EXIT_DEVICE_GONE,
            Ok(Reading::StdinClosed) | Err(RecvTimeoutError::Disconnected) => return 0,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if armed && map.is_held() && last_keep.elapsed() >= KEEP_EVERY {
            last_keep = Instant::now();
            if connection.send(&Message::JogKeep).is_err() {
                return EXIT_CONNECTION_LOST;
            }
        }
        if last_look.elapsed() >= LOOK_EVERY {
            // Idle, a look at the connection waits for the socket's own timeout: so rarely that
            // a burst of events is not held up by it.
            last_look = Instant::now();
            loop {
                match connection.try_recv(Instant::now()) {
                    Ok(Some(Frame::Core(message))) => armed = armed_in(&message).unwrap_or(armed),
                    Ok(Some(Frame::Io(_))) => {}
                    Ok(None) => break,
                    Err(_) => return EXIT_CONNECTION_LOST,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let owned: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |name| {
            owned
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.clone())
        }
    }

    #[test]
    fn s6_c01_the_hook_reads_its_environment_and_names_what_is_wrong() {
        let pin = "ab".repeat(32);
        let good = [
            ("CURVYO_HOOK_KIND", "input"),
            ("CURVYO_CONNECTOR", "127.0.0.1:7447"),
            ("CURVYO_CONNECTOR_PIN", pin.as_str()),
            ("CURVYO_ARGS", "3"),
        ];
        let params = params(env(&good), None).unwrap();
        assert_eq!(
            (params.first_step, params.connector.as_str()),
            (3, "127.0.0.1:7447")
        );
        let no_args: Vec<_> = good
            .iter()
            .map(|(k, v)| (*k, if *k == "CURVYO_ARGS" { "" } else { *v }))
            .collect();
        assert_eq!(super::params(env(&no_args), None).unwrap().first_step, 2);
        for (drop, said) in [
            ("CURVYO_HOOK_KIND", "CURVYO_HOOK_KIND is not set"),
            ("CURVYO_CONNECTOR", "CURVYO_CONNECTOR is not set"),
            ("CURVYO_CONNECTOR_PIN", "CURVYO_CONNECTOR_PIN is not set"),
        ] {
            let less: Vec<_> = good.iter().filter(|(k, _)| *k != drop).copied().collect();
            assert_eq!(super::params(env(&less), None).unwrap_err(), said);
        }
        let bad_pin = [
            ("CURVYO_HOOK_KIND", "input"),
            ("CURVYO_CONNECTOR", "x"),
            ("CURVYO_CONNECTOR_PIN", "zz"),
            ("CURVYO_ARGS", ""),
        ];
        assert!(
            super::params(env(&bad_pin), None)
                .unwrap_err()
                .contains("key hash")
        );
        let bad_arg = [
            ("CURVYO_HOOK_KIND", "input"),
            ("CURVYO_CONNECTOR", "x"),
            ("CURVYO_CONNECTOR_PIN", pin.as_str()),
            ("CURVYO_ARGS", "x"),
        ];
        assert!(
            super::params(env(&bad_arg), None)
                .unwrap_err()
                .contains("not a number")
        );
    }

    #[test]
    fn s6_c01_a_gamepad_or_a_dial_is_found_and_a_mouse_is_not() {
        let root = tempfile::tempdir().unwrap();
        let (sys, dev) = (root.path().join("sys"), root.path().join("dev"));
        for (event, rel) in [("event3", "143"), ("event7", "80")] {
            let dir = sys.join(event).join("device/capabilities");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("rel"), format!("{rel}\n")).unwrap();
        }
        assert_eq!(find_device(&sys, &dev), Some(dev.join("event7")));
        let none = tempfile::tempdir().unwrap();
        assert_eq!(find_device(none.path(), &dev), None);
        // A gamepad wins over a dial.
        let by_id = dev.join("by-id");
        std::fs::create_dir_all(&by_id).unwrap();
        std::fs::write(by_id.join("usb-Pad-event-joystick"), "").unwrap();
        std::fs::write(by_id.join("usb-Pad-joystick"), "").unwrap();
        assert_eq!(
            find_device(&sys, &dev),
            Some(by_id.join("usb-Pad-event-joystick"))
        );
    }
}
