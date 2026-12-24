//! The enrolment rows of criterion 94's penetration checklist (`specs/yccg-cloud` adrs.md §d.4,
//! plan D2c.7 leftovers): a second joiner while one pairs, a welcome after the slot expired and a
//! cancelled enrolment's welcome; none enrols the connector, the first pairing goes on.

use super::*;

fn founded_welcome(net: &mut Net, ec: ConnectionId) {
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    let (room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    net.app(room, out);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let out = enrol.welcome();
    net.enrol_out(ec, out);
    net.settle();
}

fn connector_enrolled(net: &Net) -> bool {
    net.opener_events
        .iter()
        .any(|e| matches!(e, PairEvent::Enrolled { .. }))
}

#[test]
fn d3_94_a_second_joiner_while_one_pairs_is_refused_and_the_first_enrols() {
    let mut net = Net::new();
    let (_, ec, code) = joined(&mut net);
    let (second, out) = MachineEnrol::join(URL, &code, keys(5), "Intruder", [6; 32]).unwrap();
    let sc = net.add(Party::Enrol(Box::new(second)), true);
    let before = net.enrol_events.len();
    net.enrol_out(sc, out);
    net.settle();
    assert!(
        net.enrol_events[before..]
            .iter()
            .any(|e| matches!(e, EnrolEvent::Failed(_))),
        "the second joiner fails: {:?}",
        &net.enrol_events[before..]
    );
    founded_welcome(&mut net, ec);
    assert!(connector_enrolled(&net), "the first pairing goes on");
}

#[test]
fn d3_94_a_cancelled_enrolments_welcome_enrols_nothing() {
    let mut net = Net::new();
    let (_, ec, _) = joined(&mut net);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    let out = enrol.cancel();
    net.enrol_out(ec, out);
    net.settle();
    let (room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    net.app(room, out);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    assert!(
        enrol.welcome().is_empty(),
        "a cancelled enrolment sends no welcome"
    );
    net.settle();
    assert!(!connector_enrolled(&net));
}

#[test]
fn d3_94_a_welcome_after_the_slot_expired_enrols_nothing() {
    let mut net = Net::new();
    let (_, ec, _) = joined(&mut net);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    let (room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    net.app(room, out);
    net.now = net.now.plus(curvyo_sync_core::PAIR_SLOT_LIFETIME_MS + 1);
    let out = net.slots.expire(net.now);
    net.route(out);
    net.settle();
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let out = enrol.welcome();
    net.enrol_out(ec, out);
    net.settle();
    assert!(
        !connector_enrolled(&net),
        "the expired slot carries no welcome"
    );
}

/// The code with its last secret character changed (a typo).
fn typo(code: &str) -> String {
    let mut wrong = code.to_owned();
    let last = wrong.pop().unwrap();
    wrong.push(if last == '7' { '8' } else { '7' });
    wrong
}

#[test]
fn m2_a_wrong_code_says_the_tries_the_connector_still_allows_and_the_code_still_works() {
    let mut net = Net::new();
    let mut opener =
        PairOpener::machine(URL, keys(2), "Laser PC", Some([0x5f; 32]), [2; 32]).unwrap();
    let out = opener.start().unwrap();
    let oc = net.add(Party::Opener(Box::new(opener)), true);
    net.pair_out(oc, out);
    net.settle();
    let code = net
        .opener_events
        .iter()
        .find_map(|e| match e {
            PairEvent::Code { code, .. } => Some(code.clone()),
            _ => None,
        })
        .expect("a code");

    // The first wrong code: 4 tries left, never 0.
    let (first, out) =
        MachineEnrol::join(URL, &typo(&code), keys(1), "Marc's laptop", [3; 32]).unwrap();
    let slot = first.slot();
    let fc = net.add(Party::Enrol(Box::new(first)), true);
    net.enrol_out(fc, out);
    net.settle();
    assert!(
        net.enrol_events
            .contains(&EnrolEvent::WrongCode { tries_left: 4 }),
        "{:?}",
        net.enrol_events
    );
    net.parties.remove(&fc);

    // Try again with another typo: this device counts its own wrong code before it.
    net.enrol_events.clear();
    let (mut second, out) =
        MachineEnrol::join(URL, &typo(&code), keys(1), "Marc's laptop", [4; 32]).unwrap();
    assert_eq!(second.slot(), slot, "the same slot");
    second.count_wrong_before(1);
    let sc = net.add(Party::Enrol(Box::new(second)), true);
    net.enrol_out(sc, out);
    net.settle();
    assert!(
        net.enrol_events
            .contains(&EnrolEvent::WrongCode { tries_left: 3 }),
        "{:?}",
        net.enrol_events
    );
    net.parties.remove(&sc);

    // The right code still works.
    net.enrol_events.clear();
    let (right, out) = MachineEnrol::join(URL, &code, keys(1), "Marc's laptop", [5; 32]).unwrap();
    let rc = net.add(Party::Enrol(Box::new(right)), true);
    net.enrol_out(rc, out);
    net.settle();
    assert!(
        net.enrol_events
            .iter()
            .any(|e| matches!(e, EnrolEvent::Compare { .. })),
        "{:?}",
        net.enrol_events
    );
}

#[test]
fn s1_the_founding_app_links_the_machine_room_to_its_account_and_the_connector_hears_the_owner() {
    use curvyo_sync_core::{Gate, Login, Owner};
    let ada = Owner([0xad; 16]);
    let mut net = Net::new();
    net.relay = std::mem::replace(&mut net.relay, curvyo_sync_core::Relay::new()).with_gate(Gate {
        login: Login::Open,
        enabled: [ada].into_iter().collect(),
        names: [(ada, "ada".to_owned())].into_iter().collect(),
        ..Gate::default()
    });
    let (_, ec, _) = joined(&mut net);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    let room_id = founded.room;
    let (mut room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    room.link_to_account(ada.0);
    // The page sends the account's ticket as the connection's first frame; the hub redeems it.
    let ac = net.add(Party::App(Box::new(room)), false);
    let redeemed = net.relay.ticket(ac, Some(ada), net.now);
    net.route(redeemed);
    net.app_out(ac, out);
    net.settle();
    let link = net
        .relay
        .links()
        .get(&room_id)
        .copied()
        .expect("the room is linked");
    assert_eq!(link.owner, ada);
    assert!(link.machine, "linked as a machine room");
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let out = enrol.welcome();
    net.enrol_out(ec, out);
    net.settle();
    net.connector(2);
    assert!(
        net.connector_events
            .contains(&MemberOutput::Owner("ada".into())),
        "{:?}",
        net.connector_events
    );
}

#[test]
fn s1_a_later_session_of_the_admin_links_a_room_founded_without_the_account_link() {
    use curvyo_sync_core::{Gate, Login, Owner};
    let ada = Owner([0xad; 16]);
    let mut net = Net::new();
    net.relay = std::mem::replace(&mut net.relay, curvyo_sync_core::Relay::new()).with_gate(Gate {
        login: Login::Open,
        enabled: [ada].into_iter().collect(),
        names: [(ada, "ada".to_owned())].into_iter().collect(),
        ..Gate::default()
    });
    let (_, ec, _) = joined(&mut net);
    let Some(Party::Enrol(enrol)) = net.parties.get_mut(&ec) else {
        unreachable!()
    };
    let founded = enrol.pair(&entropy(4)).expect("founded");
    let room_id = founded.room;
    let genesis = founded.founding.genesis.try_hash().expect("hash");
    let (room, out) = MachineRoom::found(
        keys(1),
        founded.room,
        URL,
        "Marc's laptop",
        founded.founding,
        net.now,
    );
    let ac = net.add(Party::App(Box::new(room)), false);
    net.app_out(ac, out);
    net.settle();
    assert!(
        net.relay.links().get(&room_id).is_none(),
        "founded unlinked"
    );
    net.parties.remove(&ac);
    // A later session of the same admin: its ticket first, then the same `Link{machine}`.
    let (mut later, out) = MachineRoom::start(
        keys(1),
        room_id,
        URL,
        "Marc's laptop",
        RoomPin {
            genesis: Some(genesis),
            heads: Vec::new(),
        },
        net.now,
    );
    later.link_to_account(ada.0);
    let lc = net.add(Party::App(Box::new(later)), false);
    let redeemed = net.relay.ticket(lc, Some(ada), net.now);
    net.route(redeemed);
    net.app_out(lc, out);
    net.settle();
    let link = net
        .relay
        .links()
        .get(&room_id)
        .copied()
        .expect("the room is linked");
    assert_eq!(link.owner, ada);
    assert!(link.machine, "linked as a machine room");
}

#[test]
fn s1_a_member_device_with_a_ticket_sends_no_link() {
    use curvyo_sync_core::{Gate, Login, Owner};
    let ada = Owner([0xad; 16]);
    let (mut net, _) = enrolled();
    net.relay = std::mem::replace(&mut net.relay, curvyo_sync_core::Relay::new()).with_gate(Gate {
        login: Login::Open,
        enabled: [ada].into_iter().collect(),
        ..Gate::default()
    });
    // The connector's identity as an app is a member of the room, not an admin.
    let (mut member, out) =
        MachineRoom::start(keys(2), RoomId(ROOM), URL, "Laser PC", net.pin(), net.now);
    member.link_to_account(ada.0);
    let mc = net.add(Party::App(Box::new(member)), false);
    let redeemed = net.relay.ticket(mc, Some(ada), net.now);
    net.route(redeemed);
    net.app_out(mc, out);
    net.settle();
    assert_eq!(net.room(mc).role(), Some(Role::Member));
    assert!(
        !net.sent.iter().any(|(c, bytes)| *c == mc
            && matches!(ClientFrame::decode(bytes), Ok(ClientFrame::Link { .. }))),
        "a member sends no Link"
    );
    assert!(net.relay.links().get(&RoomId(ROOM)).is_none());
}
