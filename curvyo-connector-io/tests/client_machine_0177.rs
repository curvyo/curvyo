//! Which machine our own client speaks to on a connector with several (`specs/0177` MM13,
//! criteria 17, 18): the picked one, never another in its place, and none before the pick.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::Instant;

use common::WAIT;
use common::shop::{Shop, machine};
use curvyo_connector_core::{
    ConfigEdit, ConnectorMachine, ControllerConfig, ErrorCode, Message, Role,
};
use curvyo_connector_io::client::{
    CONNECT_TIMEOUT, ClientError, Connection, DEFAULT_PORT, connect, open_listed,
};
use curvyo_connector_io::pin_verifier::PinMode;

fn deadline() -> Instant {
    Instant::now() + WAIT
}

fn listed(shop: &Shop) -> Connection {
    open_listed(
        &shop.server.addr().to_string(),
        DEFAULT_PORT,
        shop.server.spki(),
        &shop.owner,
        CONNECT_TIMEOUT,
    )
    .unwrap()
}

fn two_fakes() -> Shop {
    Shop::new(["Laser", "Router"].map(fake).into())
}

fn fake(name: &str) -> ConnectorMachine {
    let controller = ControllerConfig::Fake {
        lines_per_second: 20,
        alarm_at_line: None,
        spindle: false,
    };
    machine(name, controller)
}

/// MM13: nothing about a machine leaves the client before a pick, one machine or several.
#[test]
fn c18_without_a_pick_nothing_about_a_machine_is_sent() {
    for machines in [vec![fake("Laser")], vec![fake("Laser"), fake("Router")]] {
        let shop = Shop::new(machines);
        let mut client = listed(&shop);
        for message in [Message::Stop, Message::GetStatus, Message::Pause] {
            assert!(matches!(
                client.send(&message),
                Err(ClientError::NoMachinePicked)
            ));
        }
        // What concerns the connector alone still works.
        let config = client.request(&Message::GetConfig, deadline()).unwrap();
        assert!(matches!(config, Message::Config { .. }), "{config:?}");
    }
}

/// The picked machine goes, one other stays: nothing of this client ever reaches that one, and
/// the next login says what happened.
#[test]
fn c18_a_removed_machine_is_never_replaced_by_the_one_that_is_left() {
    let shop = two_fakes();
    let mut client = listed(&shop);
    let [laser, router] = [client.machines[0].id, client.machines[1].id];
    client.pick(laser, deadline()).unwrap();

    let mut owner = listed(&shop);
    let edits = vec![ConfigEdit::Remove { id: laser }];
    let applied = owner.request(&Message::EditConfig { edits }, deadline());
    assert!(matches!(applied, Ok(Message::ConfigApplied { .. })));
    let list = client.request(&Message::GetMachines, deadline()).unwrap();
    let Message::Machines { machines } = list else {
        panic!("{list:?}");
    };
    assert_eq!(machines.iter().map(|m| m.id).collect::<Vec<_>>(), [router]);
    assert_eq!(client.machine(), Some(laser));
    let refused = client.request(&Message::ReadPoints, deadline()).unwrap();
    assert!(
        matches!(
            refused,
            Message::Error {
                code: ErrorCode::UnknownMachine,
                ..
            }
        ),
        "{refused:?}"
    );

    let mut again = listed(&shop);
    let gone = again.pick(laser, deadline());
    assert_eq!(gone, Err(ClientError::MachineRemoved));
    assert_eq!(
        again.send(&Message::Stop),
        Err(ClientError::NoMachinePicked)
    );
}

/// Criterion 17: pairing works with a connector of several machines; it is one pairing for all.
#[test]
fn c17_one_code_pairs_with_every_machine_of_the_connector() {
    let shop = two_fakes();
    let ask = Message::IssueCode {
        client_name: "Desk".into(),
        role: Role::Member,
    };
    let issued = listed(&shop).request(&ask, deadline()).unwrap();
    let Message::CodeIssued { code, .. } = issued else {
        panic!("{issued:?}");
    };
    let mut fresh = connect(&shop.address(), PinMode::Capture, CONNECT_TIMEOUT).unwrap();
    let record = fresh.pair(code.expose(), "Desk", deadline()).unwrap();
    assert_eq!(fresh.machines.len(), 2);
    for n in 0..2 {
        let mut client = open_listed(
            &shop.address(),
            DEFAULT_PORT,
            record.spki,
            &record.token,
            CONNECT_TIMEOUT,
        )
        .unwrap();
        let id = client.machines[n].id;
        client.pick(id, deadline()).unwrap();
        assert_eq!(client.machine(), Some(id));
    }
}
