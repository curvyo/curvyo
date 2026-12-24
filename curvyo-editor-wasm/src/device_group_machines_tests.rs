//! `specs/yccg-cloud` d3 on the device group: an enrolled connector written on one device is
//! listed on the other (criterion 67), a profile binds to one connector at a time (Frage 3fhf A,
//! criterion 92), Remove takes it out of the list, and only an admin may enrol (ux-notes 22.3).

use curvyo_sync_core::Millis;

use super::DeviceGroupGlue;
use super::tests::{Net, ROOM, SERVER, identity, seeds};

fn pair() -> (Net, usize, usize) {
    let mut net = Net::new();
    let a = net.add(
        DeviceGroupGlue::create(SERVER, ROOM, "Desktop", &seeds(1), 11, Millis(net.now)).unwrap(),
    );
    net.run(500);
    net.devices[a].0.add_device(identity(2), "Laptop");
    net.run(200);
    let b = net.add(
        DeviceGroupGlue::join(SERVER, ROOM, "Laptop", &seeds(2), 12, Millis(net.now)).unwrap(),
    );
    net.run(1_000);
    (net, a, b)
}

fn rows(glue: &DeviceGroupGlue) -> serde_json::Value {
    serde_json::from_str(&glue.machines_json()).unwrap()
}

#[test]
fn d3_67_an_enrolled_connector_reaches_every_device_of_the_group() {
    let (mut net, a, b) = pair();
    let room = "c0".repeat(16);
    assert!(net.devices[a].0.is_group_admin());
    let genesis = "9e".repeat(32);
    assert!(
        net.devices[a]
            .0
            .set_machine(&room, "Shop laser", &genesis, &[])
    );
    net.run(500);
    assert_eq!(rows(&net.devices[b].0)[0]["label"], "Shop laser");
    assert_eq!(
        rows(&net.devices[b].0)[0]["genesis"],
        genesis,
        "the pin reaches the group"
    );
    assert_eq!(rows(&net.devices[b].0)[0]["room"], room);
    assert_eq!(net.devices[b].0.own_name(), "Laptop");
}

#[test]
fn d3_92_a_profile_binds_to_one_connector_and_remove_takes_it_out() {
    let (mut net, a, b) = pair();
    let (one, two) = ("c1".repeat(16), "c2".repeat(16));
    let genesis = "9e".repeat(32);
    net.devices[a]
        .0
        .set_machine(&one, "Shop laser", &genesis, &[]);
    net.devices[a]
        .0
        .set_machine(&two, "Garage laser", &genesis, &[]);
    assert!(net.devices[a].0.bind_profile("p1", &one));
    assert_eq!(net.devices[a].0.machine_of_profile("p1"), one);
    assert!(net.devices[a].0.bind_profile("p1", &two));
    assert_eq!(net.devices[a].0.machine_of_profile("p1"), two, "bound once");
    net.run(500);
    assert_eq!(net.devices[b].0.machine_of_profile("p1"), two);
    assert_eq!(
        rows(&net.devices[b].0)[1]["genesis"],
        genesis,
        "a binding keeps the pin"
    );
    assert!(net.devices[a].0.bind_profile("p1", ""));
    assert_eq!(net.devices[a].0.machine_of_profile("p1"), "");
    assert!(net.devices[a].0.remove_machine(&one));
    net.run(500);
    assert_eq!(rows(&net.devices[b].0).as_array().unwrap().len(), 1);
    assert!(
        !net.devices[a].0.set_machine("c1", "Short", &genesis, &[]),
        "not a room id"
    );
    assert!(
        !net.devices[a].0.set_machine(&one, "Shop laser", "9e", &[]),
        "not a genesis hash"
    );
}

#[test]
fn carried_heads_are_one_slot_per_device_and_read_as_the_union() {
    let (mut net, a, b) = pair();
    let room = "c0".repeat(16);
    let (h1, h2) = ("11".repeat(32), "22".repeat(32));
    let json = |hs: &[&String]| serde_json::to_string(hs).unwrap();
    assert!(
        !net.devices[a].0.set_machine_heads(&room, &json(&[&h1])),
        "a room without an entry writes nothing"
    );
    net.devices[a]
        .0
        .set_machine(&room, "Shop laser", &"9e".repeat(32), &[]);
    assert!(net.devices[a].0.set_machine_heads(&room, &json(&[&h1])));
    assert!(
        !net.devices[a].0.set_machine_heads(&room, &json(&[&h1])),
        "the same set writes nothing"
    );
    assert!(!net.devices[a].0.set_machine_heads(&room, "[\"zz\"]"));
    assert!(!net.devices[a].0.set_machine_heads(&room, "[]"));
    net.run(500);
    assert_eq!(rows(&net.devices[b].0)[0]["heads"], serde_json::json!([h1]));
    assert!(net.devices[b].0.set_machine_heads(&room, &json(&[&h2])));
    net.run(500);
    for device in [a, b] {
        assert_eq!(
            rows(&net.devices[device].0)[0]["heads"],
            serde_json::json!([h1, h2]),
            "every device reads the union of both slots"
        );
    }
    assert!(net.devices[a].0.remove_machine(&room));
    net.run(500);
    assert_eq!(rows(&net.devices[b].0), serde_json::json!([]));
}
