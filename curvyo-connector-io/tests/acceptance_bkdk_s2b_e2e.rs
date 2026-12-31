//! `specs/bkdk-canonical-machine-interface` S2b-C15, the guide's section "Outputs from operations",
//! at the hub with the virtual GRBL and the recording hook: the text each kind of page sends
//! (the goldens of `curvyo-editor-wasm/tests/fixtures/operation_outputs/`, the bytes Send
//! streams) runs, the hook is called and the pin word is written around the operation's moves,
//! a hold takes the hand switch of a hook and a pin and Resume sets the job's values back first,
//! and a Stop leaves the relay at its safe value.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::format_collect)]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use curvyo_connector_core::addon::{AddonConfig, PinValue};
use curvyo_connector_core::virtual_grbl::{GrblSettings, VirtualGrbl};
use curvyo_connector_core::{
    ConnectorConfig, ConnectorMachine, ControllerConfig, Dialect, JobKind, JobMode, Message, Peer,
    Role, State, Uuid,
};
use curvyo_connector_io::grbl::Timing;
use curvyo_connector_io::hooks::HookFolders;
use curvyo_connector_io::hub::{
    ControllerChoice, Hub, HubMode, HubSettings, OutputStart, SerialSettings,
};
use curvyo_connector_io::spki::SpkiHash;
use sha2::{Digest, Sha256};

const DT: Duration = Duration::from_millis(100);
/// The virtual controller's seconds per turn: the hub's clock and the machine's move together.
const STEP: f64 = 0.1;
const LIMIT: Duration = Duration::from_millis(500);
const PORT: &str = "/dev/ttyHub";

const LASER_RELAY: &str = r#"{"format":2,"laser":{"dialect":"laser-grbl"},"outputs":[
  {"output":1,"name":"Relay","kind":"digital","target":{"hook":{"id":"relay","safe":0}}}]}"#;
const LASER_PIN: &str = r#"{"format":2,"laser":{"dialect":"laser-grblhal"},"outputs":[
  {"output":2,"name":"Relay","kind":"digital","target":{"hook":{"id":"relay","safe":0}}},
  {"output":3,"name":"Light","kind":"digital","target":{"pin":{"number":3}}}]}"#;
const MILL_RELAY: &str = r#"{"format":2,"spindle":{"dialect":"mill-grbl"},"outputs":[
  {"output":1,"name":"Relay","kind":"digital","target":{"hook":{"id":"relay","safe":0}}}]}"#;
const MILL_PIN: &str = r#"{"format":2,"spindle":{"dialect":"mill-grblhal"},"outputs":[
  {"output":2,"name":"Relay","kind":"digital","target":{"hook":{"id":"relay","safe":0}}},
  {"output":3,"name":"Light","kind":"digital","target":{"pin":{"number":3}}}]}"#;

/// What a golden of the editor's session holds, as the connector gets it.
fn golden(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-editor-wasm/tests/fixtures/operation_outputs")
        .join(format!("{name}.nc"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The same job with a second operation that has no output: no word around its moves.
fn with_second_operation(first: &str, hook_off: &str) -> String {
    let at = first
        .find(hook_off)
        .expect("the first operation's off word");
    let end = at + first[at..].find('\n').unwrap() + 1;
    let (head, tail) = first.split_at(end);
    let (_, rest) = tail.split_once("G0 X0.000 Y0.000").unwrap_or((tail, ""));
    format!(
        "{head}G0 X50.000 Y50.000\nM4 S0\nG1 X60.000 Y50.000 F600 S600\nG1 X60.000 Y60.000\nM5\nG0 X0.000 Y0.000{rest}"
    )
}

struct Rig {
    hub: Hub,
    vg: VirtualGrbl,
    started: Instant,
    at: Duration,
    hooks: tempfile::TempDir,
    /// The virtual GRBL's executed moves when each hook call began, in order.
    seen: Vec<(String, usize)>,
    counted: usize,
}

fn owner() -> Peer {
    Peer::new("Laptop", Role::Owner)
}

fn rig(machine_config: &str, hal: bool, laser: bool, hook: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        curvyo_connector_io::machine_dir::path_of(dir.path(), "machine-config.json"),
        machine_config,
    )
    .unwrap();
    let hooks = tempfile::tempdir().unwrap();
    for name in ["record", "flaky", "fail"] {
        let to = hooks.path().join(name);
        let from = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/hooks")
            .join(name);
        std::fs::copy(from, &to).unwrap();
        std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let serial = SerialSettings {
        port: PORT.into(),
        baud: 115_200,
        spindle: !laser,
        timing: Timing::default(),
        cutter: None,
    };
    let started = Instant::now();
    let (hub, _notices) = Hub::new(
        HubSettings {
            state_dir: dir.path().to_owned(),
            controller: ControllerChoice::Serial(serial.clone()),
            require_local_start: false,
            connector_name: "Test".into(),
            spki: SpkiHash::of_spki_der(b"test"),
        },
        started,
    );
    hub.set_mode(HubMode::Configured(Box::new(ConnectorConfig {
        machines: vec![ConnectorMachine {
            id: None,
            name: "Workshop".into(),
            require_home: false,
            fixed: false,
            controller: ControllerConfig::GrblSerial {
                port: PORT.into(),
                baud: 115_200,
                spindle: !laser,
                homing_timeout_s: 120,
            },
            addons: vec![AddonConfig {
                id: "relay".into(),
                kind: "switch".into(),
                flow: false,
                hook: hook.into(),
                args: Vec::new(),
            }],
            locks: std::collections::BTreeMap::new(),
            inputs: Vec::new(),
        }],
        format: 4,
        name: "Workshop".into(),
        owner: None,
        listen: None,
        log_level: curvyo_connector_core::LogLevel::Info,
        advertise: true,
    })));
    hub.set_hooks(HookFolders::only(hooks.path(), dir.path()).unwrap(), LIMIT);
    hub.start_hooks(LIMIT);
    hub.attach_serial(&serial, started);
    let mut settings = GrblSettings::default();
    for (n, v) in [(30, "1000"), (32, if laser { "1" } else { "0" })] {
        settings.set(n, v).unwrap();
    }
    // keep the dir alive with the hooks
    std::mem::forget(dir);
    let mut rig = Rig {
        hub,
        vg: if hal {
            VirtualGrbl::grblhal(settings)
        } else {
            VirtualGrbl::new(settings)
        },
        started,
        at: Duration::ZERO,
        hooks,
        seen: Vec::new(),
        counted: 0,
    };
    rig.until(|r| r.hub.state() == State::Idle);
    rig
}

impl Rig {
    fn turn(&mut self) {
        self.at += DT;
        let out = self.vg.advance(STEP);
        let exchange = self.hub.exchange(&out, self.started + self.at);
        self.vg.receive(&exchange.write);
        let calls = self.calls();
        for call in calls.iter().skip(self.counted) {
            self.seen.push((call.clone(), self.vg.executed.len()));
        }
        self.counted = calls.len();
    }

    fn until(&mut self, done: impl Fn(&Self) -> bool) {
        for _ in 0..20_000 {
            if done(self) {
                return;
            }
            self.turn();
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!(
            "condition not reached; state {:?}, calls {:?}, pins {:?}, lines {:?}",
            self.hub.state(),
            self.calls(),
            self.vg.pin_log,
            self.vg.lines
        );
    }

    fn send(&mut self, message: Message) -> Vec<Message> {
        let now = self.started + self.at;
        self.hub.handle_message(message, &owner(), now)
    }

    /// Sends a page's job text and starts it.
    fn start(&mut self, text: &str, mode: JobMode) {
        let id = Uuid::from_u128(7);
        let sha256 = Sha256::digest(text.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        for message in [
            Message::SubmitJob {
                job_id: id,
                name: "page.gcode".into(),
                kind: JobKind::Job,
                dialect: Dialect::Gcode,
                mode: Some(mode),
                bytes: text.len() as u64,
                sha256,
                step_um: None,
                tools: Vec::new(),
                looped: false,
                replaces: None,
            },
            Message::JobChunk {
                job_id: id,
                index: 0,
                text: text.into(),
            },
            Message::Start { job_id: id },
        ] {
            self.send(message);
        }
    }

    /// The hook's calls so far, as `relay set 100`.
    fn calls(&self) -> Vec<String> {
        let text =
            std::fs::read_to_string(self.hooks.path().join("record.out")).unwrap_or_default();
        text.split("--\n")
            .filter(|call| !call.is_empty())
            .map(|call| {
                let get = |key: &str| {
                    call.lines()
                        .find_map(|l| l.strip_prefix(key))
                        .unwrap_or("")
                        .to_owned()
                };
                format!(
                    "{} {} {}",
                    get("CURVYO_ADDON="),
                    get("CURVYO_EVENT="),
                    get("CURVYO_VALUE=")
                )
                .trim()
                .to_owned()
            })
            .collect()
    }

    /// The calls that switched the relay, in order.
    fn sets(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter(|c| c.starts_with("relay set"))
            .collect()
    }

    fn done(&self) -> bool {
        matches!(self.hub.state(), State::Done { .. })
    }

    /// The index of the first line sent that starts with `line`; the hub sends words without spaces.
    fn position(&self, line: &str) -> usize {
        self.vg
            .lines
            .iter()
            .position(|l| l.starts_with(&line.replace(' ', "")))
            .unwrap_or_else(|| panic!("{line} not sent: {:?}", self.vg.lines))
    }

    fn relay(&self) -> Option<u8> {
        let (Message::Addons { addons, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        addons
            .iter()
            .find(|a| a.id == "relay")
            .and_then(|a| a.value)
    }

    fn pins(&self) -> Vec<PinValue> {
        let (Message::Addons { pins, .. }, _) = self.hub.subscribe_addons() else {
            panic!("no Addons");
        };
        pins
    }
}

/// S2b-C15 (a): a laser page with one operation whose Output is the relay and one without. The
/// relay is set to 100 before the first operation's moves and to 0 after them, none around the
/// second; the virtual GRBL's log shows `G4 P0` (`G4P0` on the wire) and no marker.
#[test]
fn s2b_c15_a_a_laser_page_switches_the_relay_around_its_first_operation_only() {
    let text = with_second_operation(&golden("laser_hook_digital"), "(curvyo addon relay 0)");
    let mut r = rig(LASER_RELAY, false, true, "record");
    r.start(&text, JobMode::Laser);
    r.until(Rig::done);
    assert_eq!(
        r.sets(),
        ["relay set 100", "relay set 0"],
        "{:?}",
        r.calls()
    );
    // the first operation's moves are one travel and four cuts; the second's follow the off word
    let at: Vec<usize> = r
        .seen
        .iter()
        .filter(|(c, _)| c.starts_with("relay set"))
        .map(|(_, moves)| *moves)
        .collect();
    assert_eq!(at, [0, 5], "{:?}", r.seen);
    assert!(
        r.vg.lines.iter().any(|l| l.starts_with("G4P0")),
        "{:?}",
        r.vg.lines
    );
    assert!(
        r.vg.lines.iter().all(|l| !l.contains("curvyo addon")),
        "no marker reaches the controller: {:?}",
        r.vg.lines
    );
    assert!(r.vg.pin_log.is_empty(), "a hook writes no pin word");
}

/// S2b-C15 (b): the same page against a connector whose config is keyed `laser-grblhal` and an
/// output on pin 3: `M62 P3` before and `M63 P3` after the operation's moves.
#[test]
fn s2b_c15_b_a_laser_page_writes_the_pin_words_around_its_operation_on_grblhal() {
    let text = with_second_operation(&golden("laser_pin_digital"), "M63 P3");
    let mut r = rig(LASER_PIN, true, true, "record");
    r.start(&text, JobMode::Laser);
    r.until(Rig::done);
    let (on, first_move, off, second) = (
        r.position("M62 P3"),
        r.position("G0 X10.000 Y270.000"),
        r.position("M63 P3"),
        r.position("G0 X50.000 Y50.000"),
    );
    assert!(
        on < first_move && first_move < off && off < second,
        "{:?}",
        r.vg.lines
    );
    assert_eq!(
        r.vg.pin_log
            .iter()
            .filter(|(p, _)| *p == 3)
            .collect::<Vec<_>>(),
        [&(3, 100), &(3, 0)],
        "{:?}",
        r.vg.pin_log
    );
    assert_eq!(r.sets(), Vec::<String>::new());
}

/// S2b-C15 (c): a mill page, the same, on the virtual GRBL with the hook.
#[test]
fn s2b_c15_c_a_mill_page_switches_the_relay_around_its_operation() {
    let mut r = rig(MILL_RELAY, false, false, "record");
    r.start(&golden("mill_hook_digital"), JobMode::Spindle);
    r.until(Rig::done);
    assert_eq!(
        r.sets(),
        ["relay set 100", "relay set 0"],
        "{:?}",
        r.calls()
    );
    let at: Vec<usize> = r
        .seen
        .iter()
        .filter(|(c, _)| c.starts_with("relay set"))
        .map(|(_, moves)| *moves)
        .collect();
    assert!(
        at[0] <= 2 && at[1] > at[0],
        "the relay is on for the cuts: {:?}",
        r.seen
    );
    assert!(r.vg.lines.iter().all(|l| !l.contains("curvyo addon")));
}

/// S2b-C15 (c): and on the grblHAL key with the pin; the file's `T1 M6` is the changer's, which the
/// virtual machine has none of, so the test runs the page from its spindle start on.
#[test]
fn s2b_c15_c_a_mill_page_writes_the_pin_words_on_grblhal() {
    let text = golden("mill_pin_digital").replace("T1 M6\n", "");
    let mut r = rig(MILL_PIN, true, false, "record");
    r.start(&text, JobMode::Spindle);
    r.until(Rig::done);
    let (on, cut, off) = (
        r.position("M62 P3"),
        r.position("G1 Z-1"),
        r.position("M63 P3"),
    );
    assert!(on < cut && cut < off, "{:?}", r.vg.lines);
    assert_eq!(
        r.vg.pin_log
            .iter()
            .filter(|(p, _)| *p == 3)
            .collect::<Vec<_>>(),
        [&(3, 100), &(3, 0)]
    );
}

/// A job text that switches the relay and the pin on, cuts, holds at an `M0` (the tool change's
/// hold), cuts on and switches both off.
const HOLD_JOB: &str = "G21\nG90\nM4 S0\nG4 P0\n(curvyo addon relay 100)\nM62 P3\nG1 X20 F600 S100\nM0\nG1 X40 F600 S100\nM5\nG4 P0\n(curvyo addon relay 0)\nM63 P3\nG0 X0\n";

fn held() -> Rig {
    let mut r = rig(LASER_PIN, true, true, "record");
    r.start(HOLD_JOB, JobMode::Laser);
    r.until(|r| r.hub.state() == State::Paused && r.vg.pins() == [(3, 100)]);
    r
}

/// S2b-C15 (d): at a hold the relay and the pin are switched by hand; Resume sets the job's values
/// back first (the relay by its hook, the pin by its word), then the job goes on.
#[test]
fn s2b_c15_d_a_hold_takes_the_hand_switch_and_resume_sets_the_jobs_values_back_first() {
    let mut r = held();
    let before = r.vg.executed.len();
    // the relay by hand: its hook runs, no second `start`
    assert_eq!(
        r.send(Message::SetOutput {
            output: 2,
            value: 0
        }),
        []
    );
    r.until(|r| r.relay() == Some(0));
    assert_eq!(r.sets(), ["relay set 100", "relay set 0"]);
    // the pin by hand
    let now = r.started + r.at;
    let OutputStart::Wait(wait) = r.hub.set_output(3, 0, &owner(), now) else {
        panic!("a pin answers once the controller has the word");
    };
    r.until(|r| r.vg.pins() == [(3, 0)]);
    drop(wait);
    r.until(|r| {
        r.pins()
            == [PinValue {
                output: 3,
                value: 0,
            }]
    });
    assert_eq!(
        r.hub.state(),
        State::Paused,
        "a hand switch does not end the hold"
    );
    assert_eq!(r.vg.executed.len(), before, "nothing moved");
    // Resume: both values come back before the job runs on
    r.send(Message::Resume { skip_addons: false });
    r.until(|r| r.relay() == Some(100) && r.vg.pins() == [(3, 100)]);
    let calls = r.sets();
    assert_eq!(
        calls,
        ["relay set 100", "relay set 0", "relay set 100"],
        "{calls:?}"
    );
    r.until(Rig::done);
    let pins: Vec<_> = r.vg.pin_log.iter().filter(|(p, _)| *p == 3).collect();
    assert_eq!(pins, [&(3, 100), &(3, 0), &(3, 100), &(3, 0)], "{pins:?}");
    assert_eq!(r.sets().last().map(String::as_str), Some("relay set 0"));
}

/// S2b-C15 (e): a Stop in the middle leaves the relay at its safe value and the pin off.
#[test]
fn s2b_c15_e_a_stop_leaves_the_relay_safe_and_the_pin_off() {
    let mut r = held();
    r.send(Message::Stop);
    r.until(|r| {
        matches!(
            r.hub.state(),
            State::Done { .. } | State::Alarm | State::Idle
        )
    });
    r.until(|r| r.relay() == Some(0));
    assert_eq!(r.relay(), Some(0), "the hook's safe value");
    assert!(
        r.calls().iter().any(|c| c.starts_with("relay end")),
        "the hook is told the job ended: {:?}",
        r.calls()
    );
    // the pin is off once the controller takes lines again
    r.until(|r| r.vg.pins().iter().all(|(_, v)| *v == 0));
    assert_eq!(r.vg.pins(), [(3, 0)], "state {:?}", r.hub.state());
}
