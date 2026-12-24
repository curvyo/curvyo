//! The hub's tickets, gate and links file (plan tasks B2.2 and B2.3): a ticket is used up by its
//! first look, a disabled account's connections close at once, the audit line is written before
//! `links.json`, and a failed write undoes the link and leaves the hub running.

use curvyo_account_core::{AccountId, Secret, TokenHash};
use curvyo_sync_core::{Gate, Owner, RefusalReason, RelayFrame, TicketBytes};

use super::hub_tests::{Socket, genesis, identity, new_hub};
use super::*;

const ROOM: RoomId = RoomId([0x6d; 16]);
const MARC: AccountId = AccountId([1; 16]);

fn gate_for(accounts: &[AccountId]) -> Gate {
    Gate {
        login: curvyo_sync_core::Login::Open,
        enabled: accounts.iter().map(|a| Owner(a.0)).collect(),
        ..Gate::default()
    }
}

fn set_gate(hub: &mut Hub, accounts: &[AccountId]) {
    let (done, mut ack) = oneshot::channel();
    hub.handle(ToHub::SetGate {
        gate: gate_for(accounts),
        quotas: BTreeMap::new(),
        done,
    })
    .unwrap();
    assert!(ack.try_recv().is_ok(), "answered once the gate is in force");
}

fn issue(hub: &mut Hub, ticket: [u8; 32], account: AccountId) -> bool {
    let hash: TokenHash = Secret(ticket).hash();
    let (done, mut held) = oneshot::channel();
    hub.handle(ToHub::Ticket {
        hash,
        account,
        done,
    })
    .unwrap();
    held.try_recv().unwrap()
}

fn refused(frames: &[RelayFrame]) -> Option<RefusalReason> {
    frames.iter().find_map(|f| match f {
        RelayFrame::Refused { reason } => Some(*reason),
        _ => None,
    })
}

/// The first look at a ticket uses it up: a second connection with it is `login-required`; so is
/// a ticket nobody issued; a disabled account's ticket is `account-disabled`.
#[test]
fn a_ticket_is_used_up_by_its_first_look() {
    let dir = tempfile::tempdir().unwrap();
    let mut hub = new_hub(dir.path());
    set_gate(&mut hub, &[MARC]);
    assert!(issue(&mut hub, [7; 32], MARC));
    let mut first = Socket::open(&mut hub);
    first.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([7; 32]),
        },
    );
    assert_eq!(refused(&first.drain(&mut hub)), None);
    let mut second = Socket::open(&mut hub);
    second.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([7; 32]),
        },
    );
    assert_eq!(
        refused(&second.drain(&mut hub)),
        Some(RefusalReason::LoginRequired)
    );
    let mut unknown = Socket::open(&mut hub);
    unknown.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([8; 32]),
        },
    );
    assert_eq!(
        refused(&unknown.drain(&mut hub)),
        Some(RefusalReason::LoginRequired)
    );

    assert!(issue(&mut hub, [9; 32], MARC));
    set_gate(&mut hub, &[]);
    let mut gone = Socket::open(&mut hub);
    gone.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([9; 32]),
        },
    );
    assert_eq!(
        refused(&gone.drain(&mut hub)),
        Some(RefusalReason::LoginRequired),
        "a gate without the account dropped its tickets"
    );
}

/// An owned genesis is linked; the audit line is written before the file, so an audit line that
/// cannot be written leaves no file and no link, and the hub goes on.
#[test]
fn the_audit_line_comes_before_the_links_file_and_a_failure_undoes_the_link() {
    let dir = tempfile::tempdir().unwrap();
    let admin = identity();
    let mut hub = new_hub(dir.path());
    set_gate(&mut hub, &[MARC]);
    // `audit.log` is a directory: appending to it fails, so the file must not be written.
    std::fs::create_dir_all(dir.path().join("accounts/audit.log")).unwrap();
    assert!(issue(&mut hub, [7; 32], MARC));
    let mut socket = Socket::open(&mut hub);
    socket.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([7; 32]),
        },
    );
    socket.admit(&mut hub, &admin, ROOM, 0);
    socket.send(
        &mut hub,
        &ClientFrame::Keyring {
            entry: genesis(&admin, ROOM),
        },
    );
    // What followed the failed write (the `Welcome`) is dropped; the client asks again.
    socket.drain(&mut hub);
    assert!(hub.relay.links().is_empty(), "the link went back");
    assert!(!dir.path().join("accounts/links.json").exists());
    assert!(hub.relay.room(&ROOM).is_some(), "the room itself is stored");

    // With a writable audit log the same genesis links, audit first, file second.
    std::fs::remove_dir(dir.path().join("accounts/audit.log")).unwrap();
    let other = RoomId([0x6e; 16]);
    assert!(issue(&mut hub, [8; 32], MARC));
    let mut ok = Socket::open(&mut hub);
    ok.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([8; 32]),
        },
    );
    ok.admit(&mut hub, &admin, other, 0);
    ok.send(
        &mut hub,
        &ClientFrame::Keyring {
            entry: genesis(&admin, other),
        },
    );
    ok.drain(&mut hub);
    assert_eq!(hub.relay.links().len(), 1);
    let audit = std::fs::read_to_string(dir.path().join("accounts/audit.log")).unwrap();
    assert!(
        audit.contains(&format!(
            "event=room-linked account={MARC} room={} kind=room",
            crate::store::room_hex(other)
        )),
        "{audit}"
    );
    let file = std::fs::read_to_string(dir.path().join("accounts/links.json")).unwrap();
    assert!(file.contains(&crate::store::room_hex(other)));
    assert_eq!(hub.written_links, *hub.relay.links());
}

/// A gate without an account closes its ticketed connections before the answer.
#[test]
fn a_gate_without_the_account_closes_its_connections() {
    let dir = tempfile::tempdir().unwrap();
    let admin = identity();
    let mut hub = new_hub(dir.path());
    set_gate(&mut hub, &[MARC]);
    assert!(issue(&mut hub, [7; 32], MARC));
    let mut socket = Socket::open(&mut hub);
    socket.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([7; 32]),
        },
    );
    socket.admit(&mut hub, &admin, ROOM, 0);
    socket.send(
        &mut hub,
        &ClientFrame::Keyring {
            entry: genesis(&admin, ROOM),
        },
    );
    socket.drain(&mut hub);
    set_gate(&mut hub, &[]);
    assert_eq!(
        refused(&socket.drain(&mut hub)),
        Some(RefusalReason::AccountDisabled)
    );
}

/// Task D2a.4 (yccg-cloud adrs.md §d.2.1): `Link{machine}` writes the audit line with the kind
/// `machine` and `links.json` as format 2.
#[test]
fn a_machine_link_writes_links_json_format_2() {
    let dir = tempfile::tempdir().unwrap();
    let admin = identity();
    let mut hub = new_hub(dir.path());
    set_gate(&mut hub, &[MARC]);
    assert!(issue(&mut hub, [7; 32], MARC));
    let mut socket = Socket::open(&mut hub);
    socket.send(
        &mut hub,
        &ClientFrame::Ticket {
            ticket: TicketBytes([7; 32]),
        },
    );
    socket.send(
        &mut hub,
        &ClientFrame::Hello {
            protocol: curvyo_sync_core::PROTOCOL_VERSION,
            room: ROOM,
            since_seq: 0,
            identity: admin.identity().member,
        },
    );
    let Some(RelayFrame::Challenge { nonce }) = socket.drain(&mut hub).pop() else {
        panic!("a challenge");
    };
    let mut message = b"curvyo-relay-v1".to_vec();
    message.extend_from_slice(&ROOM.0);
    message.extend_from_slice(&nonce);
    socket.send(
        &mut hub,
        &ClientFrame::Proof {
            signature: admin.sign(&message),
        },
    );
    socket.send(
        &mut hub,
        &ClientFrame::Keyring {
            entry: genesis(&admin, ROOM),
        },
    );
    socket.drain(&mut hub);
    let mut signed = b"curvyo-link-v1".to_vec();
    signed.extend_from_slice(&ROOM.0);
    signed.extend_from_slice(&MARC.0);
    signed.push(3);
    signed.extend_from_slice(&nonce);
    socket.send(
        &mut hub,
        &ClientFrame::Link {
            kind: curvyo_sync_core::LinkKind::Machine,
            signature: admin.sign(&signed),
        },
    );
    socket.drain(&mut hub);
    let file = std::fs::read_to_string(dir.path().join("accounts/links.json")).unwrap();
    assert!(file.starts_with("{\n  \"format\": 2,\n"), "{file}");
    assert!(file.contains("\"kind\": \"machine\""), "{file}");
    let audit = std::fs::read_to_string(dir.path().join("accounts/audit.log")).unwrap();
    assert!(
        audit.contains(&format!(
            "event=room-linked account={MARC} room={} kind=machine",
            crate::store::room_hex(ROOM)
        )),
        "{audit}"
    );
    assert!(hub.relay.links()[&ROOM].machine);
}
