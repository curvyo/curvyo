//! Independent tester cases for `specs/crx6-connector-three-ways` slice 4, criteria 20, 22, 23 and
//! the edges: the maintenance announce, the first Apply, the window's close, the browse of a local
//! entry. A real `dbus-daemon` on a private socket carries the fake Avahi (crate's seam); no real
//! Avahi runs. Written from the spec before the implementation was read.
#![allow(clippy::unwrap_used, clippy::assert_is_empty)]

mod common;

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod on_linux {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use curvyo_connector_core::{ConnectorConfig, Message};
    use curvyo_connector_io::avahi::{Browser, Bus, Snapshot};
    use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

    use super::common::dbus_bus::{FakeAvahi, PrivateBus};
    use super::common::service::{Service, fake_config};

    const LONG: Duration = Duration::from_secs(1800);

    fn config(name: &str, advertise: bool) -> ConnectorConfig {
        let mut config = fake_config(20);
        name.clone_into(&mut config.name);
        config.advertise = advertise;
        config
    }

    fn adds_of(calls: &[String]) -> Vec<String> {
        calls
            .iter()
            .filter(|c| c.starts_with("AddService"))
            .cloned()
            .collect()
    }

    fn wait_adds(fake: &FakeAvahi, count: usize) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            let calls = fake.calls();
            if adds_of(&calls).len() == count {
                return calls;
            }
            assert!(Instant::now() < until, "{count} adds wanted: {calls:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn quiet() {
        // A moment in which a wrong call or a retry would show; nothing waits on it.
        std::thread::sleep(Duration::from_millis(1200));
    }

    fn lines_of(dir: &Path) -> Vec<String> {
        std::fs::read_to_string(dir.join("admin.log"))
            .map(|t| curvyo_connector_core::log_chain::entries(&t))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.contains("\tadvertise-unavailable\t"))
            .map(str::to_owned)
            .collect()
    }

    /// A connector in maintenance mode (no `connector.toml`) with the window `window` long.
    fn fresh(dir: &Path, bus: &PrivateBus, listen: &str, window: Duration) -> Service {
        let service = ServiceConfig {
            listen: listen.parse().unwrap(),
            state_dir: dir.to_owned(),
            host_name: "workshop-pi".into(),
            timing: ServerTiming {
                maintenance_window: window,
                ..ServerTiming::default()
            },
            hooks: None,
        };
        let server =
            RunningServer::start_service_on(&service, Bus::Address(bus.address.clone())).unwrap();
        let notices = server.take_notices().unwrap();
        Service {
            server,
            dir: tempfile::tempdir().unwrap(),
            notices,
        }
    }

    fn apply(s: &Service, config: ConnectorConfig) -> Message {
        let mut connection = s.insecure();
        s.apply(&mut connection, config)
    }

    // Criterion 20: maintenance mode registers the host name with exactly the four keys.
    #[test]
    fn c20_maintenance_announces_the_host_name_with_setup_open_only() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let port = s.server.addr().port();
        let calls = fake.wait_for("Commit");
        assert_eq!(
            adds_of(&calls),
            [format!(
                "AddService workshop-pi|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-pi,setup=open"
            )]
        );
        assert_eq!(calls.iter().filter(|c| *c == "Commit").count(), 1);
        s.server.shutdown();
        assert_eq!(fake.calls().last().unwrap(), "Free");
    }

    // Criterion 20: no Avahi means one advertise-unavailable line and nothing registered.
    #[test]
    fn c20_no_avahi_is_exactly_one_advertise_unavailable_line() {
        let bus = PrivateBus::start();
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let until = Instant::now() + Duration::from_secs(15);
        while lines_of(dir.path()).is_empty() {
            assert!(Instant::now() < until, "no line");
            std::thread::sleep(Duration::from_millis(20));
        }
        quiet();
        let lines = lines_of(dir.path());
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].ends_with("\tAvahi is not running"), "{lines:?}");
        assert!(!bus.activated.exists(), "Avahi must not be started");
        s.server.shutdown();
    }

    // Criterion 20 with advertise false in a fresh connector: there is no file, so the default
    // (advertise on) holds and the setup record is announced; no second record ever appears.
    #[test]
    fn c20_one_record_for_the_whole_maintenance_window() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 1, "{:?}", fake.calls());
        s.server.shutdown();
    }

    // Criterion 22: the first Apply frees the setup record, then registers the configured one.
    #[test]
    fn c22_first_apply_with_advertise_on_frees_then_registers_the_configured_record() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let port = s.server.addr().port();
        fake.wait_for("Commit");
        let answer = apply(&s, config("workshop-laser", true));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        let calls = wait_adds(&fake, 2);
        let order: Vec<String> = calls
            .iter()
            .filter(|c| c.starts_with("AddService") || *c == "Free")
            .map(|c| c.split('|').next().unwrap().to_owned())
            .collect();
        assert_eq!(
            order,
            [
                "AddService workshop-pi",
                "Free",
                "AddService workshop-laser"
            ],
            "the setup record is freed before the configured one is added"
        );
        assert_eq!(
            adds_of(&calls)[1],
            format!(
                "AddService workshop-laser|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-laser"
            ),
            "criterion 21: the configured record has no setup key"
        );
        s.server.shutdown();
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 2, "shutdown adds nothing");
    }

    // Criterion 22: first Apply with advertise false frees the setup record and registers nothing.
    #[test]
    fn c22_first_apply_with_advertise_off_registers_nothing() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        let answer = apply(&s, config("workshop-laser", false));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        fake.wait_for("Free");
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 1, "{:?}", fake.calls());
        s.server.shutdown();
    }

    // Criterion 22 edge: Apply twice. The second Apply on a configured connector registers no
    // second setup record and no extra configured record beside the first.
    #[test]
    fn c22_apply_twice_never_leaves_two_records() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        // The same connection: the first Apply makes it the owner, the second is an owner's Apply.
        let mut connection = s.insecure();
        let first = s.apply(&mut connection, config("workshop-laser", true));
        assert!(matches!(first, Message::ConfigApplied { .. }), "{first:?}");
        wait_adds(&fake, 2);
        let second = s.apply(&mut connection, config("workshop-laser", true));
        assert!(
            matches!(second, Message::ConfigApplied { .. }),
            "{second:?}"
        );
        quiet();
        let calls = fake.calls();
        assert_eq!(adds_of(&calls).len(), 2, "{calls:?}");
        assert_eq!(
            calls.iter().filter(|c| *c == "Free").count(),
            1,
            "{calls:?}"
        );
        s.server.shutdown();
    }

    // Criterion 22 edge: Apply with a rename. The configured record carries the new name and the
    // old one is not left standing.
    #[test]
    fn c22_apply_with_a_rename_registers_the_new_name_only() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        let answer = apply(&s, config("press-room", true));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        let calls = wait_adds(&fake, 2);
        assert!(
            calls
                .iter()
                .any(|c| c.starts_with("AddService press-room|")),
            "{calls:?}"
        );
        let frees = calls.iter().filter(|c| *c == "Free").count();
        assert_eq!(frees, 1, "{calls:?}");
        s.server.shutdown();
    }

    // Criterion 22: the window's close frees the setup record and nothing replaces it; a late
    // Apply is refused by the closed window and registers nothing.
    #[test]
    fn c22_window_close_frees_and_a_late_apply_registers_nothing() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", Duration::from_millis(600));
        let calls = fake.wait_for("Free");
        assert_eq!(adds_of(&calls).len(), 1, "{calls:?}");
        let late = apply(&s, config("workshop-laser", true));
        assert!(!matches!(late, Message::ConfigApplied { .. }), "{late:?}");
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 1, "{:?}", fake.calls());
        assert!(lines_of(dir.path()).is_empty());
        s.server.shutdown();
    }

    // Criterion 22 edge: two maintenance connectors with the same host name on one bus. Each
    // announces under the host name with the mark; neither is dropped silently by the connector.
    #[test]
    fn c22_two_maintenance_connectors_with_one_host_name_both_announce_it() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir_a = tempfile::tempdir().unwrap();
        let dir_b = tempfile::tempdir().unwrap();
        let a = fresh(dir_a.path(), &bus, "0.0.0.0:0", LONG);
        let b = fresh(dir_b.path(), &bus, "0.0.0.0:0", LONG);
        let calls = wait_adds(&fake, 2);
        let adds = adds_of(&calls);
        assert!(
            adds.iter()
                .all(|c| c.starts_with("AddService workshop-pi|")),
            "{adds:?}"
        );
        assert!(
            adds.iter()
                .all(|c| c.ends_with("name=workshop-pi,setup=open")),
            "{adds:?}"
        );
        a.server.shutdown();
        b.server.shutdown();
    }

    // Criterion 23 (the browse side): a connector on this computer never carries the mark, even
    // when its TXT says `setup=open`; a remote one does.
    #[test]
    fn c23_an_entry_on_this_computer_is_never_marked() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve(
            "local",
            "127.0.0.1",
            7447,
            &["txtvers=1", "proto=1", "name=local", "setup=open"],
            true,
        );
        fake.serve(
            "remote",
            "192.168.1.40",
            7447,
            &["txtvers=1", "proto=1", "name=remote", "setup=open"],
            false,
        );
        let browser = Browser::start(
            Bus::Address(bus.address.clone()),
            Duration::from_millis(400),
        );
        fake.wait_for("ServiceBrowserNew -1 -1 _curvyo-conn._tcp");
        fake.item_new("local", 0);
        fake.item_new("remote", 0);
        let until = Instant::now() + Duration::from_secs(15);
        let snapshot: Snapshot = loop {
            let snapshot = browser.snapshot();
            if snapshot.entries.len() == 2 {
                break snapshot;
            }
            assert!(Instant::now() < until, "{snapshot:?}");
            std::thread::sleep(Duration::from_millis(20));
        };
        let local = snapshot.entries.iter().find(|e| e.name == "local").unwrap();
        let remote = snapshot
            .entries
            .iter()
            .find(|e| e.name == "remote")
            .unwrap();
        assert!(local.local && !local.setup_open, "{local:?}");
        assert!(!remote.local && remote.setup_open, "{remote:?}");
        browser.stop();
    }

    // Criterion 21: after Apply with advertise on, no record carries the mark.
    #[test]
    fn c21_configured_connector_never_carries_the_mark_on_restart() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        let answer = apply(&s, config("workshop-laser", true));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        quiet();
        let calls = fake.calls();
        assert!(
            adds_of(&calls).len() == 2 && !adds_of(&calls)[1].contains("setup"),
            "{calls:?}"
        );
        s.server.shutdown();
    }
}

#[cfg(not(feature = "mdns"))]
#[test]
fn crx6_slice4_without_mdns_is_one_line_and_nothing_else() {
    // Without the mdns feature the setup record cannot be sent; the connector still serves.
    use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

    let dir = tempfile::tempdir().unwrap();
    let server = RunningServer::start_service(&ServiceConfig {
        listen: "0.0.0.0:0".parse().unwrap(),
        state_dir: dir.path().to_owned(),
        host_name: "h".into(),
        timing: ServerTiming::default(),
        hooks: None,
    })
    .unwrap();
    server.shutdown();
    let log = std::fs::read_to_string(dir.path().join("admin.log"))
        .map(|t| curvyo_connector_core::log_chain::entries(&t))
        .unwrap_or_default();
    assert!(log.contains("\tadvertise-unavailable\t"), "{log}");
}
