//! `specs/0177` criteria 34 to 37: one announcement per connector, whatever it runs, with nothing
//! about its machines. A real `dbus-daemon` on a private socket carries a fake Avahi. What was
//! announced is read after `shutdown`, when no further call can come.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod on_linux {
    use std::path::Path;
    use std::time::{Duration, Instant};

    use curvyo_connector_core::{ConfigEdit, ConnectorConfig, ConnectorMachine, Message};
    use curvyo_connector_io::avahi::{Browser, Bus};
    use curvyo_connector_io::config_file;
    use curvyo_connector_io::server::{RunningServer, ServiceConfig};
    use curvyo_connector_io::token::Token;

    use super::common::dbus_bus::{FakeAvahi, PrivateBus};
    use super::common::raw_client::AllMachines;
    use super::common::service::{Service, fake_config, service_config};

    const TXT: &str = "txtvers=1,proto=2,name=workshop-laser";

    fn machine(name: &str) -> ConnectorMachine {
        ConnectorMachine {
            name: name.into(),
            ..fake_config(20).machines.remove(0)
        }
    }

    fn two_machines(advertise: bool) -> ConnectorConfig {
        ConnectorConfig {
            machines: vec![machine("Laser"), machine("Router")],
            advertise,
            ..fake_config(20)
        }
    }

    /// Not loopback, which announces nothing.
    fn start(dir: &Path, bus: &PrivateBus) -> RunningServer {
        let service = ServiceConfig {
            listen: "0.0.0.0:0".parse().unwrap(),
            ..service_config(dir, Duration::from_mins(30))
        };
        RunningServer::start_service_on(&service, Bus::Address(bus.address.clone())).unwrap()
    }

    fn adds(calls: &[String]) -> Vec<&str> {
        calls
            .iter()
            .filter(|c| c.starts_with("AddService"))
            .map(String::as_str)
            .collect()
    }

    /// A fresh connector on `bus`, set up with two machines; its owner's token.
    fn set_up(bus: &PrivateBus, fake: &FakeAvahi) -> (Service, Token) {
        let dir = tempfile::tempdir().unwrap();
        let server = start(dir.path(), bus);
        let notices = server.take_notices().unwrap();
        let service = Service {
            server,
            dir,
            notices,
        };
        fake.wait_for("Commit");
        let mut connection = service.insecure();
        let answer = service.apply(&mut connection, two_machines(true));
        let Message::ConfigApplied {
            token: Some(token), ..
        } = answer
        else {
            panic!("{answer:?}");
        };
        fake.wait_for("AddService workshop-laser|");
        (service, Token::from_hex(token.expose()).unwrap())
    }

    #[test]
    fn c34_c35_one_record_whatever_the_machines_and_nothing_about_them() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let (service, token) = set_up(&bus, &fake);
        let port = service.server.addr().port();
        // A machine that comes and one that goes change no record.
        let mut owner = AllMachines::open(&service.address(), &token);
        let router = owner.ids()[1];
        for edit in [
            ConfigEdit::Add {
                machine: machine("Plotter"),
            },
            ConfigEdit::Remove { id: router },
        ] {
            let answer = owner.ask_connector(&Message::EditConfig { edits: vec![edit] });
            assert!(
                matches!(answer, Message::ConfigApplied { .. }),
                "{answer:?}"
            );
        }
        service.server.shutdown();
        let calls = fake.calls();
        let setup = format!("AddService workshop-pi|_curvyo-conn._tcp|{port}|");
        let [first, second] = adds(&calls)[..] else {
            panic!("{calls:?}");
        };
        assert!(
            first.starts_with(&setup) && first.ends_with(",setup=open"),
            "{first}"
        );
        assert_eq!(
            second,
            format!("AddService workshop-laser|_curvyo-conn._tcp|{port}|{TXT}")
        );
    }

    #[test]
    fn c36_the_record_is_one_entry_and_the_login_lists_the_machines() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let (service, token) = set_up(&bus, &fake);
        let port = service.server.addr().port();
        fake.serve(
            "workshop-laser",
            "192.168.1.20",
            port,
            &TXT.split(',').collect::<Vec<_>>(),
            false,
        );
        let browser = Browser::start(
            Bus::Address(bus.address.clone()),
            Duration::from_millis(400),
        );
        fake.wait_for("ServiceBrowserNew");
        fake.item_new("workshop-laser", 0);
        fake.all_for_now();
        let until = Instant::now() + Duration::from_secs(15);
        let found = loop {
            let found = browser.snapshot();
            if !found.searching && !found.entries.is_empty() {
                break found;
            }
            assert!(Instant::now() < until, "{found:?}");
            std::thread::sleep(Duration::from_millis(20));
        };
        browser.stop();
        let names: Vec<&str> = found.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["workshop-laser"]);
        let listed = AllMachines::open(&service.address(), &token).listed;
        let names: Vec<&str> = listed.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Laser", "Router"]);
        service.server.shutdown();
    }

    #[test]
    fn c37_the_announce_switch_is_the_connectors() {
        for (advertise, records) in [(false, 0), (true, 1)] {
            let bus = PrivateBus::start();
            let fake = FakeAvahi::start(&bus);
            let dir = tempfile::tempdir().unwrap();
            config_file::store(dir.path(), &two_machines(advertise)).unwrap();
            let server = start(dir.path(), &bus);
            if advertise {
                fake.wait_for("Commit");
            }
            server.shutdown();
            let calls = fake.calls();
            assert_eq!(adds(&calls).len(), records, "{calls:?}");
        }
    }
}
