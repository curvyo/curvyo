//! `BackupLink` on the relay's backups (ADR zway decision 5, criterion 33): the pinned write key
//! signs the ticket's account, the id and this connection's nonce; the record's bytes never
//! change; a put never links, a delete drops the link, reads need no login and tell nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_crypto_core::{BackupContent, BackupKeys, DocumentId, IdentityKeys};
use curvyo_sync_core::{
    BACKUPS_PER_ACCOUNT_MAX, BackupExchange, BackupOutcome, Backups, ClientFrame, ConnectionId,
    Owner, RefusalReason, RelayFrame, RelayOutput, StoreOp,
};

const ALICE: Owner = Owner([0xa1; 16]);
const BOB: Owner = Owner([0xb2; 16]);

fn prf(n: u8) -> [u8; 32] {
    [n; 32]
}

fn content() -> BackupContent {
    BackupContent {
        identity: IdentityKeys::from_entropy(&[0xab; 64]).to_entropy(),
        group_room: DocumentId([0x6e; 16]),
        server: "wss://sync.example.org".to_owned(),
        label: "Firefox".to_owned(),
    }
}

/// One exchange on connection `n` for `owner`; the outcome and every store op.
fn run(
    relay: &mut Backups,
    n: u64,
    owner: Option<Owner>,
    mut exchange: BackupExchange,
) -> (BackupOutcome, Vec<StoreOp>) {
    let connection = ConnectionId(n);
    let mut ops = Vec::new();
    let mut message = Some(exchange.first_frame());
    while let Some(bytes) = message.take() {
        let out = relay.receive_as(connection, owner, &bytes, [u8::try_from(n).unwrap(); 32]);
        for output in out {
            match output {
                RelayOutput::Send { frame, .. } => {
                    message = exchange.receive(&frame.encode()).or(message);
                }
                RelayOutput::Store(op) => ops.push(op),
                RelayOutput::Close { .. } => {}
            }
        }
    }
    exchange.closed();
    (exchange.take_outcome().unwrap(), ops)
}

fn put(relay: &mut Backups, n: u64, owner: Option<Owner>, p: u8) -> BackupOutcome {
    let exchange =
        BackupExchange::write(&prf(p), &content(), &[u8::try_from(n).unwrap(); 24]).unwrap();
    run(relay, n, owner, exchange).0
}

fn link(relay: &mut Backups, n: u64, owner: Option<Owner>, p: u8) -> (BackupOutcome, Vec<StoreOp>) {
    let writer = BackupKeys::derive(&prf(p)).writer().clone();
    let account = owner.map_or([0; 16], |o| o.0);
    run(relay, n, owner, BackupExchange::link(writer, account))
}

fn record_of(relay: &mut Backups, p: u8) -> Vec<u8> {
    let out = relay.receive(
        ConnectionId(900),
        &ClientFrame::BackupGet {
            id: BackupKeys::derive(&prf(p)).id(),
        }
        .encode(),
        [0; 32],
    );
    match &out[0] {
        RelayOutput::Send {
            frame: RelayFrame::BackupRecord { record },
            ..
        } => record.clone(),
        other => panic!("no record: {other:?}"),
    }
}

#[test]
fn a_ticketed_connection_links_with_the_write_key_and_the_record_is_untouched() {
    let mut relay = Backups::default();
    assert_eq!(put(&mut relay, 1, Some(ALICE), 1), BackupOutcome::Done);
    assert!(relay.links().is_empty(), "a put never links");
    let before = record_of(&mut relay, 1);
    let (outcome, ops) = link(&mut relay, 2, Some(ALICE), 1);
    assert_eq!(outcome, BackupOutcome::Done);
    assert_eq!(
        ops,
        [StoreOp::BackupLinks],
        "the link table, not the record"
    );
    assert_eq!(record_of(&mut relay, 1), before);
    let id = BackupKeys::derive(&prf(1)).id();
    assert_eq!(relay.links().get(&id), Some(&ALICE));
    assert_eq!(relay.listed(ALICE), [(id, before.len() as u64)]);
    assert_eq!(relay.listed(BOB), []);
    // The same link again changes nothing and writes nothing.
    assert_eq!(
        link(&mut relay, 3, Some(ALICE), 1),
        (BackupOutcome::Done, vec![])
    );
    // A later put by the write key keeps the link and replaces the bytes.
    assert_eq!(put(&mut relay, 4, None, 1), BackupOutcome::Done);
    assert_eq!(relay.links().get(&id), Some(&ALICE));
}

#[test]
fn a_link_with_no_owner_an_unknown_id_or_a_wrong_key_links_nothing() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    assert_eq!(
        link(&mut relay, 2, None, 1).0,
        BackupOutcome::Refused(RefusalReason::LoginRequired)
    );
    // No owner and an id that is not stored answer alike: the login comes first.
    assert_eq!(
        link(&mut relay, 3, None, 9).0,
        BackupOutcome::Refused(RefusalReason::LoginRequired)
    );
    assert_eq!(
        link(&mut relay, 4, Some(ALICE), 9).0,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );
    // Another passkey's write key under this id: the writer of record 2 names id 1 by hand.
    let id = BackupKeys::derive(&prf(1)).id();
    let stranger = BackupKeys::derive(&prf(2));
    let connection = ConnectionId(5);
    let nonce = [5; 32];
    relay.receive_as(
        connection,
        Some(ALICE),
        &ClientFrame::BackupBegin { id }.encode(),
        nonce,
    );
    let out = relay.receive_as(
        connection,
        Some(ALICE),
        &ClientFrame::BackupLink {
            signature: stranger.writer().sign_link(&ALICE.0, &nonce),
        }
        .encode(),
        [0; 32],
    );
    assert!(matches!(
        &out[0],
        RelayOutput::Send {
            frame: RelayFrame::Refused {
                reason: RefusalReason::Forbidden
            },
            ..
        }
    ));
    assert!(relay.links().is_empty());
}

/// The signature covers the account and this connection's nonce.
#[test]
fn a_signature_for_another_account_or_another_connection_is_forbidden() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    let keys = BackupKeys::derive(&prf(1));
    let id = keys.id();
    let send = |relay: &mut Backups, n: u64, signed_for: Owner, signed_nonce: [u8; 32]| {
        let connection = ConnectionId(n);
        let nonce = [u8::try_from(n).unwrap(); 32];
        relay.receive_as(
            connection,
            Some(ALICE),
            &ClientFrame::BackupBegin { id }.encode(),
            nonce,
        );
        let out = relay.receive_as(
            connection,
            Some(ALICE),
            &ClientFrame::BackupLink {
                signature: keys.writer().sign_link(&signed_for.0, &signed_nonce),
            }
            .encode(),
            [0; 32],
        );
        matches!(
            &out[0],
            RelayOutput::Send {
                frame: RelayFrame::Refused {
                    reason: RefusalReason::Forbidden
                },
                ..
            }
        )
    };
    assert!(
        send(&mut relay, 2, BOB, [2; 32]),
        "signed for another account"
    );
    assert!(
        send(&mut relay, 3, ALICE, [2; 32]),
        "a replay: another connection's nonce"
    );
    assert!(relay.links().is_empty());
}

#[test]
fn a_link_of_another_account_moves_it_and_a_delete_drops_it() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    link(&mut relay, 2, Some(ALICE), 1);
    link(&mut relay, 3, Some(BOB), 1);
    let id = BackupKeys::derive(&prf(1)).id();
    assert_eq!(relay.links().get(&id), Some(&BOB));
    let (outcome, ops) = run(&mut relay, 4, None, BackupExchange::delete(&prf(1)));
    assert_eq!(outcome, BackupOutcome::Done);
    assert_eq!(
        ops,
        [StoreOp::DropBackup { id }, StoreOp::BackupLinks],
        "the file, then the link table"
    );
    assert!(relay.links().is_empty());
}

#[test]
fn a_read_needs_no_login_and_an_unlinked_id_reads_like_a_linked_one() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    put(&mut relay, 2, None, 2);
    link(&mut relay, 3, Some(ALICE), 2);
    for (n, p) in [(4, 1), (5, 2)] {
        assert!(matches!(
            run(&mut relay, n, None, BackupExchange::read(&prf(p))).0,
            BackupOutcome::Read(_)
        ));
    }
    assert_eq!(
        run(&mut relay, 6, None, BackupExchange::read(&prf(9))).0,
        BackupOutcome::Refused(RefusalReason::Unknown)
    );
}

#[test]
fn an_account_links_at_most_the_cap_and_deleting_it_drops_exactly_its_records() {
    let mut relay = Backups::default();
    for p in 0..=u8::try_from(BACKUPS_PER_ACCOUNT_MAX).unwrap() {
        put(&mut relay, 1, None, p);
    }
    for p in 0..u8::try_from(BACKUPS_PER_ACCOUNT_MAX).unwrap() {
        assert_eq!(link(&mut relay, 2, Some(ALICE), p).0, BackupOutcome::Done);
    }
    let last = u8::try_from(BACKUPS_PER_ACCOUNT_MAX).unwrap();
    assert_eq!(
        link(&mut relay, 3, Some(ALICE), last).0,
        BackupOutcome::Refused(RefusalReason::TooLarge)
    );
    assert_eq!(link(&mut relay, 4, Some(BOB), last).0, BackupOutcome::Done);
    let ops = relay.drop_owner(ALICE);
    assert_eq!(ops.len(), BACKUPS_PER_ACCOUNT_MAX + 1);
    assert_eq!(ops.last(), Some(&StoreOp::BackupLinks));
    assert_eq!(relay.count(), 1, "Bob's record and nothing else is left");
    assert_eq!(relay.drop_owner(ALICE), []);
}

#[test]
fn links_come_back_at_restore_only_for_records_that_are_stored() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    let id = BackupKeys::derive(&prf(1)).id();
    let gone = BackupKeys::derive(&prf(2)).id();
    let record = record_of(&mut relay, 1);
    let write_key = BackupKeys::derive(&prf(1)).write_key();
    let restored = Backups::restore(vec![curvyo_sync_core::StoredBackup {
        id,
        write_key,
        record,
    }])
    .with_links([(id, ALICE), (gone, ALICE)]);
    assert_eq!(restored.links().len(), 1);
    assert_eq!(restored.links().get(&id), Some(&ALICE));
}

/// Criterion 32d (b4b): Start over marks the account's backup links old; a second one marks
/// nothing; the same account's `BackupLink` leaves an old record old, another account's moves it
/// as current; deleting the old space drops exactly the old records.
#[test]
fn start_over_sets_the_backups_aside_and_drop_old_takes_only_them() {
    let mut relay = Backups::default();
    for p in 1..=3 {
        put(&mut relay, 1, None, p);
    }
    let [one, two, three] = [1, 2, 3].map(|p| BackupKeys::derive(&prf(p)).id());
    link(&mut relay, 2, Some(ALICE), 1);
    link(&mut relay, 3, Some(ALICE), 2);
    link(&mut relay, 4, Some(BOB), 3);
    assert_eq!(relay.start_over(ALICE), 2);
    assert_eq!(relay.start_over(ALICE), 0, "nothing current is left");
    assert_eq!(relay.old().len(), 2);
    assert_eq!(relay.current_listed(ALICE), []);
    assert_eq!(
        relay.listed(ALICE).len(),
        2,
        "still listed under the account"
    );
    assert_eq!(
        relay
            .old_listed(ALICE)
            .iter()
            .map(|(id, _)| *id)
            .collect::<Vec<_>>(),
        {
            let mut ids = vec![one, two];
            ids.sort();
            ids
        }
    );
    // The same account links an old record again: nothing changes, nothing is written.
    assert_eq!(
        link(&mut relay, 5, Some(ALICE), 1),
        (BackupOutcome::Done, vec![])
    );
    assert!(relay.old().contains(&one));
    // Another account takes the second one: current for it.
    link(&mut relay, 6, Some(BOB), 2);
    assert!(!relay.old().contains(&two));
    assert_eq!(relay.current_listed(BOB).len(), 2);
    // A new record of the account after Start over is current.
    put(&mut relay, 7, None, 4);
    link(&mut relay, 8, Some(ALICE), 4);
    let four = BackupKeys::derive(&prf(4)).id();
    assert_eq!(relay.current_listed(ALICE).len(), 1);
    let ops = relay.drop_old(ALICE);
    assert_eq!(
        ops,
        [StoreOp::DropBackup { id: one }, StoreOp::BackupLinks],
        "the file, then the link table"
    );
    assert_eq!(relay.drop_old(ALICE), []);
    assert_eq!(relay.links().get(&four), Some(&ALICE));
    assert_eq!(relay.links().get(&three), Some(&BOB));
    assert!(relay.old().is_empty());
}

#[test]
fn the_old_marks_come_back_at_restore_and_go_with_a_delete_or_the_account() {
    let mut relay = Backups::default();
    put(&mut relay, 1, None, 1);
    put(&mut relay, 2, None, 2);
    let [one, two] = [1, 2].map(|p| BackupKeys::derive(&prf(p)).id());
    let stored: Vec<curvyo_sync_core::StoredBackup> = [1, 2]
        .map(|p| curvyo_sync_core::StoredBackup {
            id: BackupKeys::derive(&prf(p)).id(),
            write_key: BackupKeys::derive(&prf(p)).write_key(),
            record: record_of(&mut relay, p),
        })
        .to_vec();
    let mut restored = Backups::restore(stored)
        .with_links([(one, ALICE), (two, ALICE)])
        .with_old([one, BackupKeys::derive(&prf(9)).id()]);
    assert_eq!(restored.old().iter().copied().collect::<Vec<_>>(), [one]);
    let (outcome, _) = run(&mut restored, 3, None, BackupExchange::delete(&prf(1)));
    assert_eq!(outcome, BackupOutcome::Done);
    assert!(restored.old().is_empty(), "the mark goes with the record");
    restored.start_over(ALICE);
    assert_eq!(restored.drop_owner(ALICE).len(), 2);
    assert!(restored.old().is_empty() && restored.links().is_empty());
}
