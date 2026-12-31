//! Which machine of a connector a profile speaks to (`specs/0177` criteria 18, 20, 41, 47, MM13).

use super::super::Session;

const A: &str = "0b9a4c1e-8f4d-4e1b-9c55-2f6d7a3b1c01";
const B: &str = "7e2d5f10-3a6b-4c8d-8e9f-0a1b2c3d4e02";

/// Own copies of a built-in of each family with a connection, at `address`.
fn shop(address: &str) -> (Session, [String; 3]) {
    let mut s = Session::new(177_001);
    let own = [
        "generic-laser",
        "generic-grbl-router",
        "generic-hpgl-cutter",
    ];
    let mut n = 0;
    let ids = own.map(|builtin| {
        n += 1;
        let id = s.duplicate_machine(builtin, [n; 16], 1).unwrap();
        s.set_machine_connection_of(&id, address, "", 115_200.0, 2);
        id
    });
    (s, ids)
}

fn held(s: &Session, id: &str) -> Option<String> {
    s.connection_of(id).unwrap().machine_id
}

fn list(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|&id| id.to_owned()).collect()
}

/// Criterion 41: one machine and nobody holds one: every profile on the connector gets it at
/// once, in its record; a profile elsewhere does not.
#[test]
fn c41_the_only_machine_goes_into_every_profile_on_the_connector() {
    let (mut s, [laser, mill, plotter]) = shop("127.0.0.1");
    s.set_machine_connection_of(&mill, "localhost:7447", "", 115_200.0, 3);
    s.set_machine_connection_of(&plotter, "elsewhere", "", 115_200.0, 3);
    s.take_machine_writes_json();

    assert!(s.take_only_machine(&laser, &list(&[A]), 4));
    assert_eq!(held(&s, &laser).as_deref(), Some(A));
    assert_eq!(held(&s, &mill).as_deref(), Some(A));
    assert_eq!(held(&s, &plotter), None);
    let writes = s.take_machine_writes_json();
    assert_eq!(writes.matches(A).count(), 2, "both records: {writes}");
    assert!(!s.take_only_machine(&laser, &list(&[A]), 5), "once");
}

/// Criteria 18, 41: several machines, or one that another profile's (removed) machine left
/// behind, are the maker's to pick.
#[test]
fn c41_several_machines_or_a_held_one_wait_for_the_pick() {
    let (mut s, [laser, mill, _]) = shop("shop");
    assert!(!s.take_only_machine(&laser, &list(&[A, B]), 3));
    assert_eq!(held(&s, &laser), None);

    assert!(s.set_connector_machine(&mill, B, 4));
    assert!(!s.take_only_machine(&laser, &list(&[A]), 5));
    assert_eq!(held(&s, &laser), None);
    assert!(!s.set_connector_machine(&laser, "Router", 6), "no id");
}

/// Criterion 41 for the cloud: a room is a connector as an address is.
#[test]
fn c41_profiles_of_one_room_take_the_machine_together() {
    let (mut s, [laser, mill, plotter]) = shop("");
    s.set_cloud_bound(&format!(
        r#"{{"{laser}":"room","{mill}":"room","{plotter}":"other"}}"#
    ));
    assert!(s.take_only_machine(&laser, &list(&[A]), 3));
    assert_eq!(held(&s, &mill).as_deref(), Some(A));
    assert_eq!(held(&s, &plotter), None);
}

/// MM13: another address clears the machine, a port keeps it, a duplicate has it too; pairing
/// again keeps it unless the connector was reset.
#[test]
fn the_machine_stays_until_the_connector_is_another_one() {
    for n in 0..3 {
        let (mut s, ids) = shop("shop");
        let id = &ids[n];
        s.set_connector_machine(id, A, 3);
        s.set_machine_connection_of(id, "shop", "COM3", 9600.0, 4);
        assert_eq!(held(&s, id).as_deref(), Some(A));
        let copy = s.duplicate_machine(id, [9; 16], 5).unwrap();
        assert_eq!(held(&s, &copy).as_deref(), Some(A));

        s.paired_again(id, false, &list(&[B]), 6);
        assert_eq!(held(&s, id).as_deref(), Some(A), "same key: removed there");
        s.paired_again(id, true, &list(&[A, B]), 7);
        assert_eq!(held(&s, id).as_deref(), Some(A), "it is still listed");
        s.paired_again(id, true, &list(&[B]), 8);
        assert_eq!(held(&s, id).as_deref(), Some(B), "reset, one machine");

        s.set_machine_connection_of(id, "other", "", 9600.0, 9);
        assert_eq!(held(&s, id), None);
    }
}

/// The page reads the machine from the profile's row.
#[test]
fn c20_the_row_names_the_machine() {
    let (mut s, [laser, ..]) = shop("shop");
    assert!(!s.machines_view_json().contains("machine_id"));
    s.set_connector_machine(&laser, A, 3);
    assert!(
        s.machines_view_json()
            .contains(&format!(r#""machine_id":"{A}""#))
    );
}
