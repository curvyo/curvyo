//! `specs/0173` slice 3, host side: criteria 23 to 25, 43 to 45 and 47. The app's browser reads
//! Avahi's `ServiceBrowser` over D-Bus; a real `dbus-daemon` on a private socket carries a fake
//! Avahi, no real daemon runs (ADR 0112 decision 7).
#![allow(clippy::unwrap_used)]

mod common;

#[cfg(all(feature = "mdns", target_os = "linux"))]
mod on_linux {
    use std::time::{Duration, Instant};

    use curvyo_connector_io::avahi::{Browser, Bus, Snapshot};

    use super::common::dbus_bus::{FakeAvahi, PrivateBus};

    fn open(bus: &PrivateBus) -> Browser {
        Browser::start(
            Bus::Address(bus.address.clone()),
            Duration::from_millis(400),
        )
    }

    fn until(browser: &Browser, what: &str, ok: impl Fn(&Snapshot) -> bool) -> Snapshot {
        let end = Instant::now() + Duration::from_secs(15);
        loop {
            let snapshot = browser.snapshot();
            if ok(&snapshot) {
                return snapshot;
            }
            assert!(Instant::now() < end, "{what}: {snapshot:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn names(snapshot: &Snapshot) -> Vec<String> {
        snapshot
            .entries
            .iter()
            .map(|e| format!("{} {}", e.name, e.address))
            .collect()
    }

    #[test]
    fn c23_c45_two_connectors_are_listed_by_name_then_address() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve(
            "Zeta",
            "192.168.1.30",
            7447,
            &["txtvers=1", "proto=1", "name=Zeta"],
            false,
        );
        fake.serve(
            "workshop",
            "192.168.1.20",
            9000,
            &["txtvers=1", "proto=1", "name=Workshop"],
            false,
        );
        let browser = open(&bus);
        fake.wait_for("ServiceBrowserNew -1 -1 _curvyo-conn._tcp");
        fake.item_new("Zeta", 0);
        fake.item_new("workshop", 0);
        let snapshot = until(&browser, "two entries", |s| s.entries.len() == 2);
        assert_eq!(
            names(&snapshot),
            ["Workshop 192.168.1.20:9000", "Zeta 192.168.1.30:7447"]
        );
        assert!(snapshot.available);
        assert_eq!(snapshot.reason, None);
        assert!(snapshot.entries.iter().all(|e| e.proto == 1 && !e.local));
        // Nothing starts the daemon (NS5).
        assert!(!bus.activated.exists());
        browser.stop();
        fake.wait_for("BrowserFree");
    }

    #[test]
    fn c24_an_entry_leaves_when_its_connector_goes_away() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve("a", "10.0.0.1", 7447, &["proto=1", "name=A"], false);
        fake.serve("b", "10.0.0.2", 7447, &["proto=1", "name=B"], false);
        let browser = open(&bus);
        fake.wait_for("ServiceBrowserNew");
        fake.item_new("a", 0);
        fake.item_new("b", 0);
        until(&browser, "both", |s| s.entries.len() == 2);
        fake.item_remove("a", 0);
        let snapshot = until(&browser, "a left", |s| s.entries.len() == 1);
        assert_eq!(names(&snapshot), ["B 10.0.0.2:7447"]);
        browser.stop();
    }

    #[test]
    fn c44_searching_ends_at_all_for_now_or_after_the_limit() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        let browser = open(&bus);
        assert!(browser.snapshot().searching, "true from the start");
        fake.wait_for("ServiceBrowserNew");
        fake.all_for_now();
        let snapshot = until(&browser, "all for now", |s| !s.searching);
        assert!(snapshot.available && snapshot.entries.is_empty());
        browser.stop();
        // Without AllForNow the limit ends it.
        let second = open(&bus);
        assert!(second.snapshot().searching);
        until(&second, "the limit", |s| !s.searching);
        second.stop();
    }

    #[test]
    fn c47_an_own_connector_is_listed_at_the_loopback() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve(
            "mine",
            "192.168.1.20",
            7447,
            &["proto=1", "name=Mine"],
            true,
        );
        let browser = open(&bus);
        fake.wait_for("ServiceBrowserNew");
        fake.item_new("mine", 0);
        let snapshot = until(&browser, "mine", |s| s.entries.len() == 1);
        assert_eq!(names(&snapshot), ["Mine 127.0.0.1:7447"]);
        assert!(snapshot.entries[0].local);
        browser.stop();
    }

    #[test]
    fn a_service_seen_over_ipv4_and_ipv6_is_one_row_and_a_newer_proto_is_kept() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve("x", "10.0.0.5", 7447, &["proto=2", "name=X"], false);
        let browser = open(&bus);
        fake.wait_for("ServiceBrowserNew");
        fake.item_new("x", 0);
        fake.item_new("x", 1);
        until(&browser, "x", |s| !s.entries.is_empty());
        std::thread::sleep(Duration::from_millis(100));
        let snapshot = browser.snapshot();
        assert_eq!(snapshot.entries.len(), 1, "{snapshot:?}");
        assert_eq!(snapshot.entries[0].proto, 2);
        browser.stop();
    }

    #[test]
    fn c25_no_avahi_says_so_in_the_fixed_words_and_starts_nothing() {
        let bus = PrivateBus::start();
        let browser = open(&bus);
        let snapshot = until(&browser, "unavailable", |s| !s.available);
        assert_eq!(snapshot.reason.as_deref(), Some("Avahi is not running"));
        assert_eq!(snapshot.entries, []);
        assert!(!snapshot.searching);
        assert!(!bus.activated.exists(), "the daemon is never started");
        browser.stop();
    }

    #[test]
    fn c25_no_system_bus_says_so() {
        let browser = Browser::start(
            Bus::Address("unix:path=/nonexistent/curvyo-no-bus".into()),
            Duration::from_secs(3),
        );
        let snapshot = until(&browser, "no bus", |s| !s.available);
        assert_eq!(snapshot.reason.as_deref(), Some("no system bus"));
        browser.stop();
    }

    #[test]
    fn c25_avahi_gone_during_the_search_empties_the_list() {
        let bus = PrivateBus::start();
        let fake = FakeAvahi::start(&bus);
        fake.serve("a", "10.0.0.1", 7447, &["proto=1", "name=A"], false);
        let browser = open(&bus);
        fake.wait_for("ServiceBrowserNew");
        fake.item_new("a", 0);
        until(&browser, "a", |s| s.entries.len() == 1);
        fake.die();
        let snapshot = until(&browser, "gone", |s| !s.available);
        assert_eq!(
            snapshot.reason.as_deref(),
            Some("Avahi stopped during the search")
        );
        assert_eq!(snapshot.entries, []);
        browser.stop();
    }
}
