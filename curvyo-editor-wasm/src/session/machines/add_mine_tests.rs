//! "Add to my machines" and a connector whose port changed (`specs/0177` criteria 59, 61, 62).

use curvyo_connector_core::MachineKind;

use super::super::Session;
use super::Family;
use super::add_mine::Listed;

const A: &str = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01";
const B: &str = "7e2d5f10-3a6b-4c8d-8e9f-0a1b2c3d4e02";
const HERE: &str = "127.0.0.1:7447";

fn listed<'a>(name: &'a str, kind: &str, spindle: bool) -> Listed<'a> {
    let kind = MachineKind::of(kind, spindle);
    Listed { id: A, name, kind }
}

/// The names of `family`'s machines, in the order of the list.
fn names(s: &Session, family: Family) -> Vec<String> {
    let rows = s.machine_rows(family).into_iter();
    rows.map(|row| row.name).collect()
}

/// Criterion 62: each kind becomes its family's Blank machine, named and bound in the one record
/// that is written, and one Undo takes it back.
#[test]
fn c62_each_kind_becomes_a_bound_machine_of_its_family_in_one_step() {
    let cases = [
        ("grbl-serial", false, Family::Laser, "blank-laser"),
        ("grbl-tcp", true, Family::Cnc, "blank-cnc"),
        ("linuxcnc-rsh", false, Family::Cnc, "blank-cnc"),
        ("hpgl-serial", false, Family::Plotter, "blank-plotter"),
    ];
    for (n, (kind, spindle, family, blank)) in (1..).zip(cases) {
        let mut s = Session::new(177_100 + u64::from(n));
        let before = names(&s, family);
        let machine = listed("Old bench", kind, spindle);
        s.add_connector_machine(&machine, HERE, [n; 16], 5).unwrap();
        s.undo();
        assert_eq!(names(&s, family), before, "{kind}: one step");
        s.take_machine_writes_json();
        let id = s.add_connector_machine(&machine, HERE, [n; 16], 5).unwrap();
        let writes = s.take_machine_writes_json();
        assert_eq!(writes.matches(A).count(), 1, "{kind}: {writes}");

        let connection = s.connection_of(&id).unwrap();
        assert_eq!(connection.connector_address, HERE);
        assert_eq!(connection.machine_id.as_deref(), Some(A));
        let default = curvyo_laser_core::Connection::default();
        assert_eq!(connection.controller_port, default.controller_port);
        assert_eq!(connection.baud_rate, default.baud_rate);
        assert_eq!(s.record_name(&id).as_deref(), Some("Old bench"));

        // The numbers are those of Add machine's Blank row.
        let plain = s.add_machine(blank, [n + 100; 16], 5).unwrap();
        s.rename_machine_record(&plain, "Old bench", 5);
        s.write_connection(&plain, connection, 5);
        let text = |s: &Session, id: &str| s.machine_record_text(id).unwrap().replace(id, "");
        assert_eq!(text(&s, &id), text(&s, &plain), "{kind}");
    }
}

/// Criterion 62: a long name is cut to 60 characters and a taken one numbered as `0026` does; a
/// room has no address.
#[test]
fn c62_the_name_is_cut_and_numbered() {
    let mut s = Session::new(177_120);
    let long = "Laser ".repeat(12);
    let mut add = |n: u8, name: &str| {
        let machine = listed(name, "fake", false);
        let id = s.add_connector_machine(&machine, "", [n; 16], 5).unwrap();
        assert_eq!(s.connection_of(&id).unwrap().connector_address, "");
        s.record_name(&id).unwrap()
    };
    assert_eq!(add(1, "Bench"), "Bench");
    assert_eq!(add(2, "Bench"), "Bench copy");
    assert_eq!(add(3, "Bench"), "Bench copy 2");
    assert!(add(4, &long).chars().count() <= 60);
    let wrong = Listed {
        id: "Router",
        name: "Router",
        kind: MachineKind::Mill,
    };
    assert_eq!(s.add_connector_machine(&wrong, HERE, [5; 16], 5), None);
}

/// Criterion 59: after the start on another port every profile on this computer's connector gets
/// it, by its machine or, when this app made the change, by the port before; the machine stays.
#[test]
fn c59_the_profiles_follow_the_port_of_this_computers_connector() {
    let mut s = Session::new(177_130);
    let mut at = |n: u8, address: &str, machine: &str| {
        let id = s.duplicate_machine("generic-laser", [n; 16], 1).unwrap();
        s.set_machine_connection_of(&id, address, "", 115_200.0, 2);
        s.set_connector_machine(&id, machine, 3);
        id
    };
    let bound = at(1, "localhost", A);
    let unbound = at(2, HERE, "");
    let tunnel = at(3, "127.0.0.1:9000", B);
    let shop = at(4, "shop", A);
    let address = |s: &Session, id: &str| s.connection_of(id).unwrap().connector_address;
    let list = [A.to_owned()];

    assert!(s.follow_local_port(7450, None, &list, 4));
    assert_eq!(address(&s, &bound), "127.0.0.1:7450");
    assert_eq!(
        s.connection_of(&bound).unwrap().machine_id.as_deref(),
        Some(A)
    );
    assert_eq!(address(&s, &unbound), HERE, "nobody said what was there");

    assert!(s.follow_local_port(7450, Some(7447), &list, 5));
    assert_eq!(address(&s, &unbound), "127.0.0.1:7450");
    assert_eq!(address(&s, &tunnel), "127.0.0.1:9000", "another connector");
    assert_eq!(address(&s, &shop), "shop");
    assert!(!s.follow_local_port(7450, Some(7447), &list, 6), "once");
}
