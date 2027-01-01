//! `specs/0169` criteria 1 to 3, 6, 9 to 13, 16, 17 and 20 for the app's side: the start and stop
//! steps against an in-process connector that follows the program's exit path, and the real
//! spawn against a stub program. Nothing here waits by the clock.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;
use std::process::Child;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curvyo_connector_core::{
    Failure, LocalSettings, LocalStatus, Message, SET_WITH_CTL, State, local_address,
};
use curvyo_connector_io::client::{CONNECT_TIMEOUT, open_paired_on};
use curvyo_connector_io::config_file;
use curvyo_connector_io::hub::ExitReason;
use curvyo_connector_io::record::PairingRecord;
use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

use crate::connector_local_run::{self as run, Deps, LocalProcess};
use crate::connector_own as own;
#[cfg(unix)]
use crate::connector_program as program;

const WAIT: Duration = Duration::from_secs(10);

/// A folder, a free port, a credential store of one slot and a launcher that starts the
/// connector in this process and ends it on `Shutdown` as the program does.
struct Rig {
    dir: tempfile::TempDir,
    port: u16,
    process: LocalProcess,
    store: Arc<Mutex<Option<Vec<u8>>>>,
    store_ok: bool,
    launches: Arc<AtomicUsize>,
    ended: Arc<Mutex<Vec<std::thread::JoinHandle<()>>>>,
}

/// A Start of a profile that has no machine yet, with no other draft.
fn pressed(settings: &LocalSettings) -> run::Wanted<'_> {
    run::Wanted {
        settings,
        profile_name: "Diode laser",
        machine: None,
        drafts: &[],
    }
}

fn free_port() -> u16 {
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    socket.local_addr().unwrap().port()
}

impl Rig {
    fn new() -> Self {
        Self {
            dir: tempfile::tempdir().unwrap(),
            port: free_port(),
            process: LocalProcess::default(),
            store: Arc::default(),
            store_ok: true,
            launches: Arc::default(),
            ended: Arc::default(),
        }
    }

    fn settings(&self) -> LocalSettings {
        LocalSettings {
            listen_port: u32::from(self.port),
            ..LocalSettings::default()
        }
    }

    fn record(&self) -> Option<PairingRecord> {
        let bytes = self.store.lock().unwrap().clone()?;
        Some(PairingRecord::from_bytes(&bytes).unwrap())
    }

    fn start(&self, settings: &LocalSettings) -> run::Started {
        self.start_for(settings, None)
    }

    fn start_for(
        &self,
        settings: &LocalSettings,
        machine: Option<curvyo_connector_core::MachineId>,
    ) -> run::Started {
        self.start_with(settings, machine, &[])
    }

    fn start_with(
        &self,
        settings: &LocalSettings,
        machine: Option<curvyo_connector_core::MachineId>,
        drafts: &[(curvyo_connector_core::MachineId, LocalSettings)],
    ) -> run::Started {
        let dir = self.dir.path().to_owned();
        let store = self.store.clone();
        let ok = self.store_ok;
        let launches = self.launches.clone();
        let ended = self.ended.clone();
        let ready = move || {
            if ok {
                Ok(())
            } else {
                Err("no store".to_owned())
            }
        };
        let save = move |record: &PairingRecord| {
            *store.lock().unwrap() = Some(record.to_bytes().to_vec());
            Ok(())
        };
        let launch = move |state_dir: &Path| {
            launches.fetch_add(1, Ordering::SeqCst);
            let server = RunningServer::start_service(&ServiceConfig {
                listen: "0.0.0.0:7447".parse().unwrap(),
                state_dir: state_dir.to_owned(),
                host_name: "test".to_owned(),
                timing: ServerTiming::default(),
                hooks: None,
            })
            .map_err(|e| Failure::Other {
                text: e.to_string(),
            })?;
            let exits = server.take_exits().unwrap();
            ended.lock().unwrap().push(std::thread::spawn(move || {
                if let Ok(ExitReason::Shutdown { .. } | ExitReason::Signal) = exits.recv() {
                    if server.stop_for_exit().is_some() {
                        server.await_exit_stop();
                    }
                    server.shutdown();
                }
            }));
            Ok::<Option<Child>, Failure>(None)
        };
        let deps = Deps {
            state_dir: &dir,
            wait: WAIT,
            client_name: "test-laptop",
            store_ready: &ready,
            save_record: &save,
            launch: &launch,
        };
        run::start(
            &deps,
            &self.process,
            self.record().as_ref(),
            &run::Wanted {
                machine,
                drafts,
                ..pressed(settings)
            },
        )
    }

    fn stop(&self, stop_running: bool) -> run::Stopped {
        run::stop(
            self.dir.path(),
            WAIT,
            &self.process,
            (self.record().as_ref(), &|_| {}),
            stop_running,
        )
    }

    fn status(&self) -> LocalStatus {
        run::status(
            self.dir.path(),
            &self.process,
            self.record().as_ref(),
            &|_| {},
        )
    }

    fn join_ended(&self) {
        for handle in self.ended.lock().unwrap().drain(..) {
            handle.join().unwrap();
        }
    }
}

fn running(status: &LocalStatus, port: u16) -> bool {
    matches!(status, LocalStatus::Running { port: p, .. } if *p == port)
}

#[test]
fn a_first_start_writes_the_file_makes_the_app_owner_and_waits_for_the_answer() {
    let rig = Rig::new();
    let started = rig.start(&rig.settings());
    assert!(running(&started.status, rig.port), "{:?}", started.status);
    assert!(!started.already_running);

    let config = config_file::load(rig.dir.path()).unwrap().unwrap();
    assert_eq!(config.name, "Diode laser");
    assert_eq!(
        config.listen.as_deref(),
        Some(format!("127.0.0.1:{}", rig.port).as_str())
    );
    assert_eq!(local_address(Some(&config)).port(), rig.port);
    // The app is owner: its stored token logs in and the connector is configured, no window.
    let record = rig.record().expect("the pairing is stored");
    let address = format!("127.0.0.1:{}", rig.port);
    let (connection, _) = open_paired_on(
        &address,
        rig.port,
        record.spki,
        &record.token,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    assert_eq!(
        connection.session.map(|(name, _)| name).as_deref(),
        Some("test-laptop")
    );
    assert_eq!(
        connection.greeting.mode,
        Some(curvyo_connector_core::ConnectorMode::Configured { owner: None })
    );

    // A second session of the app (a new process table) still finds it and can stop it.
    let again = LocalProcess::default();
    let seen = run::status(rig.dir.path(), &again, rig.record().as_ref(), &|_| {});
    assert!(running(&seen, rig.port), "{seen:?}");
    assert_eq!(rig.stop(false).status, LocalStatus::NotRunning);
    rig.join_ended();
    assert_eq!(rig.status(), LocalStatus::NotRunning);
}

#[test]
fn start_with_a_connector_running_starts_nothing_a_second_time() {
    let rig = Rig::new();
    assert!(running(&rig.start(&rig.settings()).status, rig.port));
    let second = rig.start(&rig.settings());
    assert!(second.already_running);
    assert!(running(&second.status, rig.port));
    assert_eq!(rig.launches.load(Ordering::SeqCst), 1);
    rig.stop(false);
    rig.join_ended();
}

/// `specs/0177` UX review 3: two connections that have not logged in fill the connector's places
/// for this computer; the status is still "running", never "another program".
#[test]
fn a_refused_place_is_no_other_program() {
    let rig = Rig::new();
    rig.start(&rig.settings());
    let held: Vec<_> = (0..2)
        .map(|_| std::net::TcpStream::connect(("127.0.0.1", rig.port)).unwrap())
        .collect();
    assert!(running(&rig.status(), rig.port), "{:?}", rig.status());
    drop(held);
}

#[test]
fn a_port_held_by_another_program_is_not_started_and_nothing_is_written() {
    let rig = Rig::new();
    let _held = std::net::TcpListener::bind(("127.0.0.1", rig.port)).unwrap();
    let started = rig.start(&rig.settings());
    assert_eq!(
        started.status.text(),
        format!("Not started: port {} is already in use", rig.port)
    );
    assert_eq!(rig.launches.load(Ordering::SeqCst), 0);
    assert!(
        std::fs::read_dir(rig.dir.path()).unwrap().next().is_none(),
        "the directory is still fresh"
    );
}

#[test]
fn settings_the_connector_would_refuse_start_nothing() {
    let rig = Rig::new();
    let bad = LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        homing_timeout_s: 0,
        ..rig.settings()
    };
    let started = rig.start(&bad);
    assert_eq!(
        started.status.text(),
        "Not started: Homing timeout is invalid"
    );
    assert_eq!(rig.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn no_credential_store_leaves_the_directory_fresh() {
    let mut rig = Rig::new();
    rig.store_ok = false;
    let started = rig.start(&rig.settings());
    assert!(
        started
            .status
            .text()
            .starts_with("Not started: the pairing cannot be stored"),
        "{}",
        started.status.text()
    );
    assert!(std::fs::read_dir(rig.dir.path()).unwrap().next().is_none());
}

#[test]
fn an_invalid_file_is_reported_in_the_connectors_words_and_never_overwritten() {
    let rig = Rig::new();
    let text = "format = 1\nname = \"x\"\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 0\n";
    std::fs::write(rig.dir.path().join("connector.toml"), text).unwrap();
    let shown = rig.status();
    assert_eq!(
        shown.text(),
        "Not started: controller.baud: 0 is not from 1 to 4,000,000"
    );
    let started = rig.start(&rig.settings());
    assert!(
        started
            .status
            .text()
            .starts_with("Not started: controller.baud")
    );
    assert_eq!(
        std::fs::read_to_string(rig.dir.path().join("connector.toml")).unwrap(),
        text
    );
    assert_eq!(rig.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn a_foreign_controller_file_refuses_a_start_like_the_remote_apply() {
    let rig = Rig::new();
    let text =
        "format = 2\nname = \"x\"\n[controller]\nkind = \"hpgl-serial\"\nport = \"/dev/ttyUSB0\"\n";
    std::fs::write(rig.dir.path().join("connector.toml"), text).unwrap();
    let started = rig.start(&rig.settings());
    assert!(
        started.status.text().contains(SET_WITH_CTL),
        "{}",
        started.status.text()
    );
    assert_eq!(
        std::fs::read_to_string(rig.dir.path().join("connector.toml")).unwrap(),
        text
    );
    assert_eq!(rig.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn a_directory_set_up_before_keeps_its_owners_and_the_app_cannot_stop_it() {
    let rig = Rig::new();
    // `curvyoctl` or another app made the directory: the file and an owner entry exist.
    let config = rig.settings().apply(None, "Shop laser");
    curvyo_connector_io::local_setup::provision_owner(rig.dir.path(), &config, "curvyoctl")
        .unwrap();
    let before = std::fs::read_to_string(rig.dir.path().join("clients.json")).unwrap();
    let started = rig.start(&LocalSettings {
        require_home: true,
        ..rig.settings()
    });
    assert!(running(&started.status, rig.port), "{:?}", started.status);
    assert!(rig.record().is_none(), "the app added no owner");
    assert_eq!(
        before,
        std::fs::read_to_string(rig.dir.path().join("clients.json")).unwrap()
    );
    let kept = config_file::load(rig.dir.path()).unwrap().unwrap();
    assert_eq!(kept.name, "Shop laser", "the name is kept");
    assert!(kept.machines[0].require_home, "the app's keys are written");
    // Without an owner pairing the app sees a connector it cannot stop.
    assert_eq!(rig.status(), LocalStatus::OwnerNeeded { port: rig.port });
    assert_eq!(
        rig.stop(true).status,
        LocalStatus::OwnerNeeded { port: rig.port }
    );
    let owner = curvyo_connector_io::clients::Clients::new(rig.dir.path())
        .list()
        .unwrap();
    assert_eq!(owner.len(), 1);
}

#[test]
fn stop_asks_before_it_ends_a_running_job() {
    let rig = Rig::new();
    assert!(running(&rig.start(&rig.settings()).status, rig.port));
    let record = rig.record().unwrap();
    let address = format!("127.0.0.1:{}", rig.port);
    let (mut owner, _) = open_paired_on(
        &address,
        rig.port,
        record.spki,
        &record.token,
        CONNECT_TIMEOUT,
    )
    .unwrap();
    // 5000 lines at the fake's 20 a second: the job runs for the whole test.
    let job = "G1 X1\n".repeat(5000);
    let sent = owner
        .send_job("long.gcode", &job, Instant::now() + WAIT)
        .unwrap();
    owner
        .send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
    let until = Instant::now() + WAIT;
    loop {
        match owner.recv_message(until).unwrap() {
            Message::Status {
                state: State::Running,
                ..
            } => break,
            Message::Error { code, .. } => panic!("refused: {code:?}"),
            _ => {}
        }
    }
    let asked = rig.stop(false);
    assert!(asked.job_running, "{:?}", asked.status);
    assert!(running(&asked.status, rig.port), "nothing was stopped");
    let done = rig.stop(true);
    assert!(!done.job_running);
    assert_eq!(done.status, LocalStatus::NotRunning);
    rig.join_ended();
}

// -- the real spawn, against a stub program -------------------------------------------------

#[cfg(unix)]
fn stub(dir: &Path, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let path = dir.join("curvyo-connector-server");
    std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn the_program_is_looked_for_in_the_apps_folder_only() {
    use std::os::unix::fs::PermissionsExt as _;
    let empty = tempfile::tempdir().unwrap();
    let missing = program::find_program(empty.path()).unwrap_err();
    assert_eq!(
        missing.text(),
        format!(
            "Not started: connector program not found in {}",
            empty.path().display()
        )
    );
    let here = tempfile::tempdir().unwrap();
    let path = stub(here.path(), "exit 0");
    assert_eq!(program::find_program(here.path()).unwrap(), path);
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        program::find_program(here.path()).unwrap_err().text(),
        format!("Not started: no permission to run {}", path.display())
    );
}

#[cfg(unix)]
#[test]
fn the_program_gets_the_state_directory_only_and_an_emptied_output_log() {
    let here = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let program = stub(here.path(), "echo \"args:$#:$1:$2\"; echo \"line two\"");
    std::fs::write(state.path().join("output.log"), "from an earlier run\n").unwrap();
    let mut child = program::spawn(&program, state.path()).unwrap();
    assert!(child.wait().unwrap().success());
    let log = std::fs::read_to_string(state.path().join("output.log")).unwrap();
    assert_eq!(
        log,
        format!("args:2:--state-dir:{}\nline two\n", state.path().display())
    );
    assert_eq!(run::last_line(state.path()).as_deref(), Some("line two"));
}

#[cfg(target_os = "linux")]
#[test]
fn the_program_runs_in_a_process_group_of_its_own() {
    let here = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let program = stub(here.path(), "cut -d' ' -f5 /proc/$$/stat");
    let mut child = program::spawn(&program, state.path()).unwrap();
    child.wait().unwrap();
    let theirs: u32 = std::fs::read_to_string(state.path().join("output.log"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let ours: u32 = std::fs::read_to_string("/proc/self/stat")
        .unwrap()
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .nth(2)
        .unwrap()
        .parse()
        .unwrap();
    assert_ne!(theirs, ours, "not the app's group");
    assert_eq!(theirs, child.id(), "its own group");
}

#[cfg(unix)]
#[test]
fn a_program_that_ends_by_itself_is_reported_with_its_last_line() {
    let here = tempfile::tempdir().unwrap();
    let rig = Rig::new();
    let program = stub(here.path(), "echo boom; exit 3");
    let state = rig.dir.path().to_owned();
    let launch = move |dir: &Path| program::spawn(&program, dir).map(Some);
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = Deps {
        state_dir: &state,
        wait: WAIT,
        client_name: "test-laptop",
        store_ready: &ready,
        save_record: &save,
        launch: &launch,
    };
    let started = run::start(&deps, &rig.process, None, &pressed(&rig.settings()));
    assert_eq!(
        started.status.text(),
        format!("Not started: no answer on port {} in 10 s: boom", rig.port)
    );
    // The same process, seen later, is a connector that stopped by itself.
    assert_eq!(
        rig.status().text(),
        "Stopped unexpectedly (exit code 3): boom"
    );
}

/// Starts `script` as the program, then reads the status `looks` times; the launcher counts.
#[cfg(unix)]
fn ended_by_itself(script: &str, looks: usize) -> (Vec<String>, usize) {
    let here = tempfile::tempdir().unwrap();
    let rig = Rig::new();
    let program = stub(here.path(), script);
    let launches = Arc::new(AtomicUsize::new(0));
    let counted = launches.clone();
    let launch = move |dir: &Path| {
        counted.fetch_add(1, Ordering::SeqCst);
        program::spawn(&program, dir).map(Some)
    };
    let state = rig.dir.path().to_owned();
    let ready = || Ok(());
    let keep = |_: &PairingRecord| Ok(());
    let deps = Deps {
        state_dir: &state,
        wait: WAIT,
        client_name: "test-laptop",
        store_ready: &ready,
        save_record: &keep,
        launch: &launch,
    };
    run::start(&deps, &rig.process, None, &pressed(&rig.settings()));
    let texts = (0..looks).map(|_| rig.status().text()).collect();
    (texts, launches.load(Ordering::SeqCst))
}

#[cfg(unix)]
#[test]
fn crx6_18_a_panic_exit_and_a_kill_each_show_their_reason_and_nothing_restarts() {
    let (texts, launches) = ended_by_itself("echo 'thread panicked'; exit 101", 3);
    assert_eq!(
        texts,
        vec!["Stopped unexpectedly (exit code 101): thread panicked"; 3]
    );
    assert_eq!(launches, 1, "only the press of Start launched it");
    let (texts, launches) = ended_by_itself("kill -9 $$", 3);
    assert_eq!(texts, vec!["Stopped unexpectedly (signal 9)"; 3]);
    assert_eq!(launches, 1);
}

#[cfg(unix)]
#[test]
fn crx6_18_the_exit_status_becomes_a_code_or_a_signal() {
    use std::os::unix::process::ExitStatusExt as _;
    let of = |raw| program::exit_of(std::process::ExitStatus::from_raw(raw));
    assert_eq!(of(101 << 8).as_deref(), Some("exit code 101"));
    assert_eq!(of(0).as_deref(), Some("exit code 0"));
    assert_eq!(of(9).as_deref(), Some("signal 9"));
    assert_eq!(of(15).as_deref(), Some("signal 15"));
}

const FIXED_MILL: &str = "format = 10\nname = \"Mill 1\"\nfixed = true\n\n[controller]\nkind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 250000\nspindle = true\n";

#[test]
fn crx6_14_a_start_that_would_change_what_a_fixed_machine_is_writes_nothing_and_names_the_field() {
    let rig = Rig::new();
    let file = rig.dir.path().join("connector.toml");
    std::fs::write(&file, FIXED_MILL).unwrap();
    // The form holds the machine as it was before the mark: another baud rate and a Laser.
    let settings = LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        baud: 115_200,
        spindle: true,
        ..rig.settings()
    };
    let started = rig.start(&settings);
    let text = started.status.text();
    assert!(
        text.contains("controller.baud") && text.contains("fixed to this machine at the connector"),
        "{text}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), FIXED_MILL);
    assert_eq!(rig.launches.load(Ordering::SeqCst), 0);
}

#[test]
fn crx6_14_a_start_of_the_same_machine_keeps_the_mark_and_the_frozen_keys() {
    let rig = Rig::new();
    let file = rig.dir.path().join("connector.toml");
    let text = FIXED_MILL.replace(
        "kind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 250000\nspindle = true",
        "kind = \"fake\"",
    );
    std::fs::write(&file, &text).unwrap();
    let before = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    let settings = LocalSettings {
        require_home: true,
        ..rig.settings()
    };
    let _ = rig.start(&settings);
    let after = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    assert!(after.machines[0].fixed && after.machines[0].require_home);
    assert_eq!(after.name, before.name);
    assert_eq!(after.machines[0].controller, before.machines[0].controller);
    assert_eq!(after.format, 12);
}

#[test]
fn crx6_14_a_start_of_an_unchanged_grbl_serial_fixed_file_is_not_refused() {
    let rig = Rig::new();
    let file = rig.dir.path().join("connector.toml");
    std::fs::write(&file, FIXED_MILL).unwrap();
    // The form shows the file's frozen rows and changes only an editable one.
    let settings = LocalSettings {
        port: Some("/dev/ttyUSB0".into()),
        baud: 250_000,
        spindle: true,
        require_home: true,
        ..rig.settings()
    };
    let started = rig.start(&settings);
    assert!(
        !started.status.text().contains("fixed to this machine"),
        "{}",
        started.status.text()
    );
    let after = curvyo_connector_io::config_file::load(rig.dir.path())
        .unwrap()
        .unwrap();
    assert!(after.machines[0].fixed && after.machines[0].require_home);
    assert_eq!(after.name, "Mill 1");
    assert_eq!(rig.launches.load(Ordering::SeqCst), 1);
}

// Tester cases for `specs/crx6-connector-three-ways` slice 3, criterion 18 (independent of the
// implementer's `crx6_18_*` tests above): a Stop by the user, outside signals, edge outputs, and
// that Start after a crash starts the program once more.

#[cfg(unix)]
#[test]
fn tester_crx6_18_a_stop_by_the_user_is_not_unexpectedly() {
    let rig = Rig::new();
    let started = rig.start(&rig.settings());
    assert!(running(&started.status, rig.port), "{:?}", started.status);
    assert_eq!(rig.stop(false).status, LocalStatus::NotRunning);
    rig.join_ended();
    let text = rig.status().text();
    assert_eq!(text, "Not running");
    assert!(!text.contains("Stopped unexpectedly"), "{text}");
}

#[cfg(unix)]
#[test]
fn tester_crx6_18_a_signal_15_from_outside_shows_its_reason_without_restart() {
    let (texts, launches) = ended_by_itself("kill -15 $$", 2);
    assert_eq!(texts, vec!["Stopped unexpectedly (signal 15)"; 2]);
    assert_eq!(launches, 1);
}

#[cfg(unix)]
#[test]
fn tester_crx6_18_exit_code_0_without_stop_is_still_unexpectedly() {
    let (texts, launches) = ended_by_itself("echo bye; exit 0", 1);
    assert_eq!(texts, vec!["Stopped unexpectedly (exit code 0): bye"]);
    assert_eq!(launches, 1);
}

#[cfg(unix)]
#[test]
fn tester_crx6_18_an_empty_output_log_gives_no_colon() {
    let (texts, launches) = ended_by_itself("exit 2", 1);
    assert_eq!(texts, vec!["Stopped unexpectedly (exit code 2)"]);
    assert_eq!(launches, 1);
}

#[cfg(unix)]
#[test]
fn tester_crx6_18_a_very_long_last_line_is_shown_whole() {
    let line = "x".repeat(5000);
    let (texts, _) = ended_by_itself("head -c 5000 /dev/zero | tr '\\0' x; echo; exit 4", 1);
    assert_eq!(texts.len(), 1);
    assert_eq!(
        texts[0],
        format!("Stopped unexpectedly (exit code 4): {line}")
    );
}

#[cfg(unix)]
#[test]
fn tester_crx6_18_start_after_a_crash_launches_once_more_when_pressed() {
    let here = tempfile::tempdir().unwrap();
    let rig = Rig::new();
    let program = stub(here.path(), "echo boom; exit 101");
    let launches = Arc::new(AtomicUsize::new(0));
    let counted = launches.clone();
    let launch = move |dir: &Path| {
        counted.fetch_add(1, Ordering::SeqCst);
        program::spawn(&program, dir).map(Some)
    };
    let state = rig.dir.path().to_owned();
    let ready = || Ok(());
    let save = |_: &PairingRecord| Ok(());
    let deps = Deps {
        state_dir: &state,
        wait: WAIT,
        client_name: "test-laptop",
        store_ready: &ready,
        save_record: &save,
        launch: &launch,
    };
    let settings = rig.settings();
    run::start(&deps, &rig.process, None, &pressed(&settings));
    assert_eq!(launches.load(Ordering::SeqCst), 1);
    assert_eq!(
        rig.status().text(),
        "Stopped unexpectedly (exit code 101): boom"
    );
    // Start is offered: pressing it launches the program once more and nothing else does.
    run::start(&deps, &rig.process, None, &pressed(&settings));
    assert_eq!(launches.load(Ordering::SeqCst), 2);
}

// -- one pairing for this computer, whichever machine row asks (`specs/crx6`) ----------------

const FIRST: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const SECOND: &str = "7a2d3b5f-0c4e-4d2b-9f30-1b2c3d4e5f60";

/// A started connector, a credential store and two machine records.
struct Machines {
    rig: Rig,
    home: tempfile::TempDir,
    store: curvyo_storage_io::CredentialStore,
}

impl Machines {
    fn started() -> Self {
        let rig = Rig::new();
        assert!(running(&rig.start(&rig.settings()).status, rig.port));
        let home = tempfile::tempdir().unwrap();
        let store = curvyo_storage_io::CredentialStore::file(home.path(), "pass").unwrap();
        std::fs::create_dir(home.path().join("machines")).unwrap();
        let machines = Self { rig, home, store };
        machines.record_file(FIRST);
        machines.record_file(SECOND);
        machines
    }

    fn folders(&self) -> own::Folders {
        own::Folders {
            state: self.rig.dir.path().to_owned(),
            machines: self.home.path().join("machines"),
        }
    }

    fn record_file(&self, id: &str) {
        let file = self
            .folders()
            .machines
            .join(curvyo_laser_core::record_file_name(id));
        std::fs::write(file, "{}").unwrap();
    }

    /// The owner's record as an older install kept it: under the profile that started.
    fn keep_under(&self, id: &str, record: &PairingRecord) {
        self.store
            .set(&crate::connector::record_name(id), &record.to_bytes())
            .unwrap();
    }

    fn name_of(&self, id: &str, address: &str) -> String {
        own::name_in(&self.store, &self.folders(), id, address)
    }

    fn end(&self) {
        self.rig.stop(true);
        self.rig.join_ended();
    }
}

#[test]
fn a_pairing_kept_under_one_profile_serves_status_stop_and_link_of_every_local_one() {
    let machines = Machines::started();
    let rig = &machines.rig;
    machines.keep_under(FIRST, &rig.record().unwrap());

    // The link and the jobs of the second machine use the app's record.
    assert_eq!(machines.name_of(SECOND, ""), own::THIS_COMPUTER);
    assert_eq!(machines.name_of(FIRST, ""), own::THIS_COMPUTER);
    let record = own::owner_record(&machines.store, &machines.folders()).unwrap();
    let address = format!("127.0.0.1:{}", rig.port);
    open_paired_on(
        &address,
        rig.port,
        record.spki,
        &record.token,
        CONNECT_TIMEOUT,
    )
    .unwrap();

    // Deleting the first machine forgets its own record only.
    crate::connector::forget_record(&machines.store, FIRST).unwrap();
    assert_eq!(machines.name_of(SECOND, &address), own::THIS_COMPUTER);
    let record = own::owner_record(&machines.store, &machines.folders()).unwrap();
    let seen = run::status(rig.dir.path(), &rig.process, Some(&record), &|_| {});
    assert!(running(&seen, rig.port), "{seen:?}");
    let stopped = run::stop(
        rig.dir.path(),
        WAIT,
        &rig.process,
        (Some(&record), &|_| {}),
        false,
    );
    assert_eq!(stopped.status, LocalStatus::NotRunning);
    rig.join_ended();
}

#[test]
fn another_computer_or_another_port_keeps_the_profiles_own_record() {
    let machines = Machines::started();
    machines.keep_under(FIRST, &machines.rig.record().unwrap());
    let port = machines.rig.port;
    for address in [
        format!("192.168.1.9:{port}"),
        "nuc.local".to_owned(),
        format!("127.0.0.1:{}", port.wrapping_add(1).max(1)),
    ] {
        assert_eq!(
            machines.name_of(SECOND, &address),
            crate::connector::record_name(SECOND),
            "{address}"
        );
    }
    for address in [format!("localhost:{port}"), format!("[::1]:{port}")] {
        let name = machines.name_of(SECOND, &address);
        assert_eq!(name, own::THIS_COMPUTER, "{address}");
    }
    machines.end();
}

#[test]
fn a_members_pairing_and_a_foreign_connectors_stay_per_profile() {
    let machines = Machines::started();
    let owner = machines.rig.record().unwrap();
    // The same key, a token `clients.json` does not list as an owner's.
    let member = PairingRecord {
        spki: owner.spki,
        token: curvyo_connector_io::token::Token::generate().unwrap(),
        connector_name: "Diode laser".to_owned(),
    };
    machines.keep_under(FIRST, &member);
    assert!(own::owner_record(&machines.store, &machines.folders()).is_none());
    assert_eq!(
        machines.name_of(FIRST, ""),
        crate::connector::record_name(FIRST)
    );
    // Without a pairing of its own a hand-started connector is still not Curvyo's.
    let seen = run::status(
        machines.rig.dir.path(),
        &machines.rig.process,
        None,
        &|_| {},
    );
    assert_eq!(
        seen,
        LocalStatus::OwnerNeeded {
            port: machines.rig.port
        }
    );
    // The owner's pairing of another profile is found beside the member's.
    machines.keep_under(SECOND, &owner);
    assert_eq!(machines.name_of(FIRST, ""), own::THIS_COMPUTER);
    machines.rig.stop(true);
    machines.rig.join_ended();
}

/// `specs/0177` 3.6: with a second machine the owner's status and Stop still work; they name none.
#[test]
fn a_connector_with_two_machines_is_seen_and_stopped() {
    let rig = Rig::new();
    let started = rig.start(&rig.settings());
    assert!(running(&started.status, rig.port), "{:?}", started.status);
    let record = rig.record().unwrap();
    let address = format!("127.0.0.1:{}", rig.port);
    let mut owner =
        crate::connector_dial::test_links::logged_in(&address, 0, &record, &|_| {}).unwrap();
    let mut machine = config_file::load(rig.dir.path())
        .unwrap()
        .unwrap()
        .machines
        .remove(0);
    "Router".clone_into(&mut machine.name);
    let edits = vec![curvyo_connector_core::ConfigEdit::Add { machine }];
    let added = owner.request(&Message::EditConfig { edits }, Instant::now() + WAIT);
    assert!(
        matches!(added, Ok(Message::ConfigApplied { .. })),
        "{added:?}"
    );
    drop(owner);

    assert!(running(&rig.status(), rig.port), "{:?}", rig.status());
    assert_eq!(rig.stop(false).status, LocalStatus::NotRunning);
    rig.join_ended();
}

/// `specs/0177` criterion 59: a Listen port applied to the running connector waits for its next
/// start; until then status, Stop, the form and the pairing find it on the port in use.
#[test]
fn c59_a_changed_listen_port_counts_from_the_next_start() {
    use crate::connector_local::LocalView;
    use crate::connector_local_setup as here;
    use crate::connector_setup::SetupAnswer;
    use crate::connector_setup_view::SetupView;

    let rig = Rig::new();
    let _ = rig.start(&rig.settings());
    let record = rig.record().unwrap();
    let open = |address: &str| {
        crate::connector_dial::test_links::logged_in(address, 0, &record, &|_| {})
            .map_err(crate::connector_link::LinkError::from)
    };
    let dir = rig.dir.path();
    let form = |answer| match answer {
        SetupAnswer::Shown {
            view: SetupView::Form { settings, from, .. },
        } => (*settings, *from),
        other => panic!("{other:?}"),
    };
    let waits = |view: &LocalView| {
        let next = view.next_start;
        [next.listen_port, next.reachable, next.advertise]
    };
    let view = || LocalView::of(rig.status(), false, false).with_files(dir);
    assert_eq!(waits(&view()), [false; 3]);
    assert_eq!(view().machines.len(), 1);

    let (mut settings, from) = form(here::read(dir, None, &open));
    let next = free_port();
    settings.listen_port = u32::from(next);
    settings.advertise = false;
    let (after, _) = form(here::apply(dir, "laptop", &from, &settings, &open));
    assert_eq!(after.listen_port, u32::from(next));
    assert!(running(&rig.status(), rig.port), "{:?}", rig.status());
    assert_eq!(waits(&view()), [true, false, true]);
    assert_eq!(own::address_in_use(dir), format!("127.0.0.1:{}", rig.port));

    assert_eq!(rig.stop(false).status, LocalStatus::NotRunning);
    rig.join_ended();
    let started = rig.start(&settings);
    assert!(running(&started.status, next), "{:?}", started.status);
    assert_eq!(waits(&view()), [false; 3]);
    let _ = rig.stop(false);
    rig.join_ended();
}

/// `specs/0177` criterion 49: Start writes the profile's own machine; the other keeps its entry.
#[test]
fn c49_start_writes_the_connector_and_its_own_machine_only() {
    let rig = Rig::new();
    let mut config = rig.settings().apply(None, "Shop");
    let mut second = config.machines[0].clone();
    "Router".clone_into(&mut second.name);
    config.machines.push(second);
    config_file::store(rig.dir.path(), &config).unwrap();
    let devices = curvyo_connector_io::ports::Devices::default();
    let edit = |edits| {
        let made = |_: &_| edits;
        curvyo_connector_io::local_setup::edit_config(rig.dir.path(), &devices, "x", made)
            .unwrap()
            .config
    };
    let from = curvyo_connector_core::ConnectorFields::of(&config);
    let to = curvyo_connector_core::ConnectorFields {
        advertise: false,
        ..from.clone()
    };
    let before = edit(vec![curvyo_connector_core::ConfigEdit::Connector {
        from,
        to,
    }]);

    let settings = LocalSettings {
        require_home: true,
        advertise: false,
        ..rig.settings()
    };
    let started = rig.start_for(&settings, before.machines[1].id);
    assert!(
        matches!(
            started.status,
            LocalStatus::OwnerNeeded { .. } | LocalStatus::Running { .. }
        ),
        "{:?}",
        started.status
    );
    let after = config_file::load(rig.dir.path()).unwrap().unwrap();
    assert_eq!(after.machines[0], before.machines[0]);
    assert!(after.machines[1].require_home);
}

/// An upgraded install: the file is of an older format and names no id, the profile holds the one
/// the connector gave the machine. The form shows the file's rows and Start keeps them.
#[test]
fn c2_49_a_start_for_a_machine_whose_old_file_has_no_id_keeps_its_controller() {
    use crate::connector_local::settings_in;

    let id = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01";
    let write = |kind: &str| {
        let rig = Rig::new();
        std::fs::create_dir_all(rig.dir.path().join("machines").join(id)).unwrap();
        let file = rig.dir.path().join("connector.toml");
        let text = format!(
            "format = 10\nname = \"Mill 1\"\nlisten = \"127.0.0.1:{}\"\n\n[controller]\n{kind}",
            rig.port
        );
        std::fs::write(&file, &text).unwrap();
        (rig, file, text)
    };
    let id = id.parse().ok();

    let grbl = "kind = \"grbl-serial\"\nport = \"/dev/ttyUSB0\"\nbaud = 250000\nspindle = true\n";
    let (rig, ..) = write(grbl);
    let load = || config_file::load(rig.dir.path()).unwrap().unwrap();
    let before = load();
    assert_eq!(before.machines[0].id, None);
    let shown = settings_in(&before, id);
    assert_eq!((shown.baud, shown.spindle), (250_000, true));
    let settings = LocalSettings {
        require_home: true,
        ..shown
    };
    let _ = rig.start_for(&settings, id);
    let after = load();
    assert_eq!(after.machines[0].controller, before.machines[0].controller);
    assert!(after.machines[0].require_home);

    let (rig, file, text) = write("kind = \"hpgl-serial\"\nport = \"/dev/ttyUSB0\"\n");
    let started = rig.start_for(&rig.settings(), id);
    assert!(started.status.text().contains(SET_WITH_CTL));
    assert_eq!(std::fs::read_to_string(file).unwrap(), text);
}

/// `specs/0177` criterion 49: one Start writes every complete draft, also one that takes the port
/// another lets go; an incomplete one stays a draft and every other machine keeps its entry.
#[test]
fn c49_one_start_writes_every_complete_draft() {
    let rig = Rig::new();
    let on = |port: &str| LocalSettings {
        port: Some(port.to_owned()),
        ..rig.settings()
    };
    let mut config = rig.settings().apply(None, "Shop");
    config.machines = [
        ("Laser", "/dev/a"),
        ("Router", "/dev/b"),
        ("Spare", "/dev/c"),
    ]
    .map(|(name, port)| on(port).new_machine(name))
    .to_vec();
    for (machine, digit) in config.machines.iter_mut().zip(["1", "2", "3"]) {
        let id = format!("0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c0{digit}");
        machine.id = id.parse().ok();
    }
    config_file::store(rig.dir.path(), &config).unwrap();
    let ids: Vec<_> = config.machines.iter().map(|m| m.id.unwrap()).collect();

    let half = LocalSettings {
        network: Some(curvyo_connector_core::NetworkMachine {
            host: String::new(),
            port: 23,
        }),
        ..rig.settings()
    };
    let drafts = [(ids[1], on("/dev/a")), (ids[2], half)];
    let started = rig.start_with(&on("/dev/b"), Some(ids[0]), &drafts);
    let answered = matches!(
        started.status,
        LocalStatus::OwnerNeeded { .. } | LocalStatus::Running { .. }
    );
    assert!(answered, "{:?}", started.status);
    let after = config_file::load(rig.dir.path()).unwrap().unwrap();
    let want = [on("/dev/b"), on("/dev/a"), on("/dev/c")].map(|s| s.new_machine("").controller);
    let got: Vec<_> = after.machines.iter().map(|m| &m.controller).collect();
    assert_eq!(got, want.iter().collect::<Vec<_>>());
    assert_eq!(after.machines[2], config.machines[2]);
}

/// `specs/0177` criterion 31: the first Start makes one machine named after the connector, and
/// the view names it, which is what binds the profile.
#[test]
fn c31_the_first_start_makes_one_machine_and_names_it() {
    let rig = Rig::new();
    let started = rig.start(&rig.settings());
    let view = crate::connector_local::LocalView::of(started.status, false, false)
        .with_files(rig.dir.path());
    let config = config_file::load(rig.dir.path()).unwrap().unwrap();
    let [only] = &config.machines[..] else {
        panic!("{:?}", config.machines);
    };
    assert_eq!(only.name, config.name);
    assert_eq!(view.machines, [only.id.unwrap()]);
    let _ = rig.stop(false);
    rig.join_ended();
}
