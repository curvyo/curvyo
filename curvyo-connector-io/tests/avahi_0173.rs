//! `specs/0173` slice 2, criteria 12 to 22 and 28: the connector announces itself through Avahi
//! over D-Bus. A real `dbus-daemon` on a private socket carries a fake Avahi; no real Avahi runs.
#![allow(clippy::unwrap_used, clippy::assert_is_empty)]

mod common;

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod on_linux {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use curvyo_connector_core::{ConnectorConfig, Message};
    use curvyo_connector_io::avahi::Bus;
    use curvyo_connector_io::config_file;
    use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

    use super::common::dbus_bus::{FakeAvahi, PrivateBus};
    use super::common::service::{Service, deadline, fake_config, service_in};

    fn config(name: &str, listen: Option<&str>, advertise: bool) -> ConnectorConfig {
        let mut config = fake_config(20);
        name.clone_into(&mut config.name);
        config.listen = listen.map(str::to_owned);
        config.advertise = advertise;
        config
    }

    fn start(dir: &Path, bus: &PrivateBus) -> RunningServer {
        start_on(dir, Bus::Address(bus.address.clone()))
    }

    fn start_on(dir: &Path, bus: Bus) -> RunningServer {
        let service = ServiceConfig {
            // Not loopback unless the configuration says so.
            listen: "0.0.0.0:0".parse().unwrap(),
            state_dir: dir.to_owned(),
            host_name: "workshop-pi".into(),
            timing: ServerTiming::default(),
            hooks: None,
        };
        RunningServer::start_service_on(&service, bus).unwrap()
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

    fn wait_line(dir: &Path) -> Vec<String> {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            let lines = lines_of(dir);
            if !lines.is_empty() {
                return lines;
            }
            assert!(Instant::now() < until, "no advertise-unavailable line");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn quiet() {
        // A moment in which a wrong call or a retry would show; nothing waits on it.
        std::thread::sleep(Duration::from_millis(1200));
    }

    #[test]
    fn c12_c13_c14_one_service_with_exactly_three_txt_keys_freed_on_exit() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("workshop-laser", None, true)).unwrap();
        let server = start(dir.path(), &bus);
        let port = server.addr().port();
        let calls = fake.wait_for("Commit");
        let adds: Vec<_> = calls
            .iter()
            .filter(|c| c.starts_with("AddService"))
            .collect();
        assert_eq!(
            adds,
            [&format!(
                "AddService workshop-laser|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-laser"
            )]
        );
        assert_eq!(calls.iter().filter(|c| *c == "Commit").count(), 1);
        server.shutdown();
        // Freed before shutdown returned.
        assert_eq!(fake.calls().last().unwrap(), "Free");
        assert!(lines_of(dir.path()).is_empty());
    }

    #[test]
    fn c15_a_restart_with_a_new_name_replaces_the_entry() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("first", None, true)).unwrap();
        let first = start(dir.path(), &bus);
        fake.wait_for("Commit");
        first.shutdown();
        config_file::store(dir.path(), &config("second", None, true)).unwrap();
        let server = start(dir.path(), &bus);
        let calls = fake.wait_for("AddService second");
        let kinds: Vec<&str> = calls
            .iter()
            .filter(|c| c.starts_with("AddService") || *c == "Free")
            .map(|c| c.split('|').next().unwrap())
            .collect();
        assert_eq!(kinds, ["AddService first", "Free", "AddService second"]);
        server.shutdown();
    }

    #[test]
    fn c16_no_avahi_is_one_line_and_never_starts_the_daemon() {
        let bus = PrivateBus::start();
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("a", None, true)).unwrap();
        let server = start(dir.path(), &bus);
        let lines = wait_line(dir.path());
        assert!(lines[0].ends_with("\tAvahi is not running"), "{lines:?}");
        quiet();
        assert_eq!(lines_of(dir.path()).len(), 1, "no retry loop");
        assert!(
            !bus.activated.exists(),
            "the bus was not asked to start Avahi"
        );
        // It serves as without `advertise`.
        assert!(std::net::TcpStream::connect(("127.0.0.1", server.addr().port())).is_ok());
        server.shutdown();

        // No bus at all.
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("a", None, true)).unwrap();
        let server = start_on(
            dir.path(),
            Bus::Address("unix:path=/nonexistent/bus".into()),
        );
        assert!(wait_line(dir.path())[0].contains("\tno D-Bus: "));
        server.shutdown();
    }

    #[test]
    fn c17_avahi_disappearing_is_one_line_and_the_connector_keeps_serving() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("a", None, true)).unwrap();
        let server = start(dir.path(), &bus);
        fake.wait_for("Commit");
        fake.die();
        let lines = wait_line(dir.path());
        assert!(lines[0].ends_with("\tAvahi went away"), "{lines:?}");
        quiet();
        assert_eq!(lines_of(dir.path()).len(), 1);
        assert!(std::net::TcpStream::connect(("127.0.0.1", server.addr().port())).is_ok());
        server.shutdown();
    }

    #[test]
    fn c18_advertise_false_registers_nothing() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("a", None, false)).unwrap();
        let server = start(dir.path(), &bus);
        quiet();
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        assert!(lines_of(dir.path()).is_empty());
        server.shutdown();
    }

    #[test]
    fn c19_a_renamed_instance_keeps_the_connectors_own_name() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("workshop-laser", None, true)).unwrap();
        let server = start(dir.path(), &bus);
        fake.wait_for("Commit");
        fake.group_state
            .store(3, std::sync::atomic::Ordering::Relaxed);
        fake.wait_for("GetAlternativeServiceName");
        let calls = {
            let until = Instant::now() + Duration::from_secs(15);
            loop {
                let calls = fake.calls();
                if calls.iter().filter(|c| c.starts_with("AddService")).count() == 2 {
                    break calls;
                }
                assert!(Instant::now() < until, "{calls:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        let last = calls.iter().rfind(|c| c.starts_with("AddService")).unwrap();
        let port = server.addr().port();
        assert_eq!(
            last,
            &format!(
                "AddService workshop-laser #2|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-laser"
            )
        );
        assert!(calls.contains(&"Reset".to_owned()));
        server.shutdown();
    }

    fn adds_of(calls: &[String]) -> Vec<&String> {
        calls
            .iter()
            .filter(|c| c.starts_with("AddService"))
            .collect()
    }

    /// A connector in maintenance mode (no `connector.toml`) on `bus`, the window `window` long.
    fn start_fresh(dir: &Path, bus: &PrivateBus, listen: &str, window: Duration) -> Service {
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

    const LONG: Duration = Duration::from_secs(1800);

    // crx6 criterion 20: the maintenance record is the host name with exactly four TXT keys.
    #[test]
    fn c20_maintenance_mode_announces_the_host_name_with_setup_open() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let port = s.server.addr().port();
        let calls = fake.wait_for("Commit");
        assert_eq!(
            adds_of(&calls),
            [&format!(
                "AddService workshop-pi|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-pi,setup=open"
            )]
        );
        assert!(lines_of(dir.path()).is_empty());
        s.server.shutdown();
        assert_eq!(fake.calls().last().unwrap(), "Free");
    }

    // crx6 criterion 20: no Avahi is the one `advertise-unavailable` line, and no registration.
    #[test]
    fn c20_maintenance_mode_without_avahi_writes_one_line() {
        let bus = PrivateBus::start();
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let lines = wait_line(dir.path());
        assert!(lines[0].ends_with("\tAvahi is not running"), "{lines:?}");
        quiet();
        assert_eq!(lines_of(dir.path()).len(), 1);
        s.server.shutdown();
    }

    // crx6 criterion 20 and 0173 criterion 16: no Avahi in maintenance mode, then the first Apply
    // asks again with the same reason, which is still the one line.
    #[test]
    fn c20_no_avahi_in_maintenance_then_apply_is_still_one_line() {
        let bus = PrivateBus::start();
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        wait_line(dir.path());
        let mut connection = s.insecure();
        let answer = s.apply(&mut connection, config("workshop-laser", None, true));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        quiet();
        assert_eq!(lines_of(dir.path()).len(), 1, "{:?}", lines_of(dir.path()));
        s.server.shutdown();
    }

    // crx6 criterion 20 and 0173 criterion 28: a loopback fresh connector stays silent, with a line.
    #[test]
    fn c20_a_loopback_maintenance_connector_says_so_and_registers_nothing() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "127.0.0.1:0", LONG);
        let lines = wait_line(dir.path());
        assert!(
            lines[0].ends_with("\tlistening on this computer only"),
            "{lines:?}"
        );
        quiet();
        assert_eq!(lines_of(dir.path()).len(), 1);
        assert!(fake.calls().is_empty(), "{:?}", fake.calls());
        s.server.shutdown();
    }

    // crx6 criterion 22: the first Apply frees the setup record, then registers the configured one.
    #[test]
    fn c22_the_first_apply_replaces_the_setup_record_with_the_configured_one() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        let port = s.server.addr().port();
        fake.wait_for("Commit");
        let mut connection = s.insecure();
        let answer = s.apply(&mut connection, config("workshop-laser", None, true));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        let until = Instant::now() + Duration::from_secs(15);
        let calls = loop {
            let calls = fake.calls();
            if adds_of(&calls).len() == 2 {
                break calls;
            }
            assert!(Instant::now() < until, "{calls:?}");
            std::thread::sleep(Duration::from_millis(20));
        };
        let kinds: Vec<&str> = calls
            .iter()
            .filter(|c| c.starts_with("AddService") || *c == "Free")
            .map(|c| c.split('|').next().unwrap())
            .collect();
        assert_eq!(
            kinds,
            [
                "AddService workshop-pi",
                "Free",
                "AddService workshop-laser"
            ],
            "stop comes before start: no second record beside the first"
        );
        assert_eq!(
            adds_of(&calls)[1],
            &format!(
                "AddService workshop-laser|_curvyo-conn._tcp|{port}|txtvers=1,proto=1,name=workshop-laser"
            ),
            "criterion 21: no `setup` key once configured"
        );
        s.server.shutdown();
    }

    // crx6 criterion 22: `advertise = false` in the applied config registers nothing after Apply.
    #[test]
    fn c22_apply_with_advertise_off_leaves_only_the_free() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", LONG);
        fake.wait_for("Commit");
        let mut connection = s.insecure();
        let answer = s.apply(&mut connection, config("workshop-laser", None, false));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        fake.wait_for("Free");
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 1, "{:?}", fake.calls());
        s.server.shutdown();
    }

    // crx6 criterion 22: the window's close frees the setup record; nothing replaces it.
    #[test]
    fn c22_the_windows_close_frees_the_setup_record() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        // The window is injected short, but long enough for the first registration: the close
        // comes after the Commit, and the wait is on the fake's recorded Free.
        let s = start_fresh(dir.path(), &bus, "0.0.0.0:0", Duration::from_secs(3));
        fake.wait_for("Commit");
        let calls = fake.wait_for("Free");
        assert_eq!(adds_of(&calls).len(), 1, "{calls:?}");
        quiet();
        assert_eq!(adds_of(&fake.calls()).len(), 1);
        assert!(lines_of(dir.path()).is_empty());
        s.server.shutdown();
    }

    #[test]
    fn c28_a_loopback_listen_does_not_advertise_and_says_so() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let dir = tempfile::tempdir().unwrap();
        config_file::store(dir.path(), &config("a", Some("127.0.0.1:0"), true)).unwrap();
        let server = start(dir.path(), &bus);
        let lines = wait_line(dir.path());
        assert!(
            lines[0].ends_with("\tlistening on this computer only"),
            "{lines:?}"
        );
        quiet();
        assert!(fake.calls().is_empty());
        server.shutdown();
    }

    #[test]
    fn c21_advertise_is_shown_and_set_like_any_other_key() {
        let s = service_in(tempfile::tempdir().unwrap(), Duration::from_secs(1800));
        let mut connection = s.insecure();
        let answer = s.apply(&mut connection, config("a", None, false));
        assert!(
            matches!(answer, Message::ConfigApplied { .. }),
            "{answer:?}"
        );
        let text = s.file("connector.toml");
        assert!(text.contains("advertise = false"), "{text}");
        assert!(text.starts_with("format = 3\n"), "{text}");
        let _ = deadline();
    }
}

#[cfg(not(feature = "mdns"))]
#[test]
fn c22_without_mdns_the_key_is_accepted_and_one_line_says_so() {
    use curvyo_connector_io::config_file;
    use curvyo_connector_io::server::{RunningServer, ServerTiming, ServiceConfig};

    let dir = tempfile::tempdir().unwrap();
    let mut config = common::service::fake_config(20);
    config.listen = Some("0.0.0.0:0".to_owned());
    config_file::store(dir.path(), &config).unwrap();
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
        .unwrap();
    assert!(
        log.contains("\tadvertise-unavailable\tconnector\t\tnot supported on this platform"),
        "{log}"
    );
}
