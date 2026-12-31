//! What the desktop app reads and changes of a connector's machines (`specs/0177` criteria 23, 26
//! to 30, 53): against a connector in this process, then on the file it left.
#![allow(clippy::unwrap_used)]

use curvyo_connector_core::{State, decode_envelope};

use super::*;
use crate::connector_dial::test_links::logged_in;
use crate::connector_dial::tests::Shop;

const TWO: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/messages/machines_two.json");
const STATUS: &str =
    include_str!("../../curvyo-connector-core/tests/fixtures/envelopes/status_machine.json");

#[test]
fn c23_two_machines_and_the_status_of_one_are_read() {
    let list = decode_envelope(TWO).unwrap();
    assert_eq!(list.machine, None);
    let Message::Machines { machines } = list.message else {
        panic!("not the list");
    };
    assert_eq!(machines.len(), 2);
    assert_ne!(machines[0].id, machines[1].id);
    let status = decode_envelope(STATUS).unwrap();
    assert_eq!(status.machine, Some(machines[0].id));
    assert!(matches!(
        status.message,
        Message::Status {
            state: State::Running,
            ..
        }
    ));
}

/// Criterion 17: a connector of protocol 1 is one line for its row and no machines.
#[test]
fn old_connector_row() {
    use crate::connector_pairing::run_test;
    use curvyo_connector_io::client::ClientError;

    let old = LinkError::from(ClientError::ProtocolMismatch { connector: 1 });
    let answer = serde_json::to_value(run_test(Err(old), None)).unwrap();
    assert_eq!(
        answer,
        serde_json::json!({
            "kind": "failed",
            "error": { "kind": "protocolMismatch", "connector": 1 }
        })
    );
}

fn change(json: serde_json::Value) -> ListEdit {
    serde_json::from_value(json).unwrap()
}

/// An Add as the page sends it, on the serial port `port`.
fn add(name: &str, port: &str) -> ListEdit {
    let settings = LocalSettings {
        port: Some(port.to_owned()),
        ..LocalSettings::default()
    };
    let settings = serde_json::to_value(settings).unwrap();
    change(serde_json::json!({ "act": "add", "name": name, "settings": settings }))
}

/// The id a new machine got, and the names of the list now.
fn edited(answer: &SetupAnswer) -> (Option<MachineId>, Vec<String>) {
    let json = serde_json::to_value(answer).unwrap();
    assert_eq!(json["kind"], "edited", "{answer:?}");
    let names = json["machines"].as_array().unwrap().iter();
    let names = names.map(|m| m["name"].as_str().unwrap().to_owned());
    let id = json["added"].as_str().and_then(|id| id.parse().ok());
    (id, names.collect())
}

/// Criteria 26, 27, 28, 30, 53: the three acts reach the running connector, then its file once it
/// has stopped.
#[test]
fn c26_c53_the_list_is_edited_over_the_wire_and_then_in_the_file() {
    let shop = Shop::new(&["Laser"]);
    let address = shop.address();
    let open = |a: &str| logged_in(a, 0, &shop.record, &|_| {}).map_err(LinkError::from);
    let act = |list: &ListEdit| edit(&mut open(&address).unwrap(), list);
    let (id, names) = edited(&act(&add("Router", "/dev/ttyR")));
    assert_eq!(names, ["Laser", "Router"]);
    let router = shop.server.config().unwrap().machines[1].clone();
    assert_eq!((router.id, router.controller.kind()), (id, "grbl-serial"));
    let id = id.unwrap();
    let to = serde_json::json!({ "act": "rename", "id": id, "from": "Router", "to": "Mill" });
    assert_eq!(edited(&act(&change(to))).1, ["Laser", "Mill"]);
    // Two machines on one port: the holder's name, as the row says it.
    let answer = act(&add("Third", "/dev/ttyR"));
    let SetupAnswer::Refused { text, .. } = &answer else {
        panic!("{answer:?}");
    };
    assert_eq!(text, "controller.kind: used by Mill");

    shop.server.close();
    let Shop {
        server,
        dir,
        machines,
        ..
    } = shop;
    drop(server);
    let nobody = |_: &str| -> Result<Connection, LinkError> { panic!("nothing is dialled") };
    let act = |list: &ListEdit| edit_here(dir.path(), "laptop", list, &nobody);
    let (third, names) = edited(&act(&add("Third", "/dev/ttyT")));
    assert_eq!(names, ["Laser", "Mill", "Third"]);
    for (gone, left) in [
        (third.unwrap(), vec!["Laser", "Mill"]),
        (id, vec!["Laser"]),
        (machines[0], vec![]),
    ] {
        let remove = change(serde_json::json!({ "act": "remove", "id": gone }));
        assert_eq!(edited(&act(&remove)), (None, left_names(&left)));
    }
    let config = config_file::load(dir.path()).unwrap().unwrap();
    assert!(config.machines.is_empty(), "set up, without a machine");
}

fn left_names(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// Criterion 53, MM17: a connector that runs and does not answer keeps its file.
#[test]
fn c53_a_running_connector_that_is_silent_keeps_its_list() {
    let shop = Shop::new(&["Laser"]);
    let silent = |_: &str| Err(LinkError::TimedOut);
    let answer = edit_here(shop.dir.path(), "laptop", &add("Router", "/dev/r"), &silent);
    assert_eq!(answer, failed(LinkError::TimedOut));
    assert_eq!(shop.server.config().unwrap().machines.len(), 1);
}

/// Criterion 29: the refusal of a race, in the words of the row.
#[test]
fn c29_a_job_that_began_between_the_presses_keeps_the_machine() {
    let shop = Shop::new(&["Laser", "Router"]);
    let open = || logged_in(&shop.address(), 0, &shop.record, &|_| {}).unwrap();
    let until = || std::time::Instant::now() + std::time::Duration::from_secs(20);
    let mut holder = open();
    holder.pick(shop.machines[1], until()).unwrap();
    holder.send_job("job", "G21\n", until()).unwrap();
    let remove = change(serde_json::json!({ "act": "remove", "id": shop.machines[1] }));
    let answer = edit(&mut open(), &remove);
    let text = "A job is running on this machine".to_owned();
    assert_eq!(answer, SetupAnswer::Busy { text });
}

/// A file of an older format names no id: its only machine is meant (criterion 53).
#[test]
fn c53_the_only_machine_of_an_old_file_is_renamed_without_an_id() {
    let dir = tempfile::tempdir().unwrap();
    let old = "format = 10\nname = \"Mill 1\"\n\n[controller]\nkind = \"fake\"\n";
    std::fs::write(dir.path().join("connector.toml"), old).unwrap();
    let nobody = |_: &str| Err(LinkError::NotPaired);
    let to = serde_json::json!({ "act": "rename", "id": null, "from": "Mill 1", "to": "Mill" });
    let answer = edit_here(dir.path(), "laptop", &change(to), &nobody);
    assert_eq!(edited(&answer), (None, left_names(&["Mill"])));
}

/// Criterion 15: what a new machine's controller pick reads.
#[test]
fn c15_the_offer_names_the_devices_that_are_taken() {
    let shop = Shop::new(&["Laser"]);
    let mut link = logged_in(&shop.address(), 0, &shop.record, &|_| {}).unwrap();
    let _ = edit(&mut link, &add("Router", "/dev/ttyR"));
    let json = serde_json::to_value(devices(&mut link)).unwrap();
    assert_eq!(json["kind"], "devices");
    assert_eq!(json["taken"][0]["name"], "Router");
    assert_eq!(json["taken"][0]["ports"], serde_json::json!(["/dev/ttyR"]));
    assert_eq!(json["taken"].as_array().unwrap().len(), 1);
}
