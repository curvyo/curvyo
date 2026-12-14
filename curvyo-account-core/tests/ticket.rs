//! The relay tickets (plan task B2.2): single use, 60 seconds, only a hash in memory, the limits.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use sha2::Digest as _;

use curvyo_account_core::{
    AccountId, Seconds, Secret, TICKET_LIFETIME, TICKETS_MAX, TICKETS_PER_ACCOUNT_MAX, Tickets,
    TicketsFull, TokenHash, UnixTime,
};

const T: UnixTime = UnixTime(1_797_235_200);
const MARC: AccountId = AccountId([1; 16]);
const BEN: AccountId = AccountId([2; 16]);

fn hash(n: u32) -> TokenHash {
    let mut bytes = [0_u8; 32];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    Secret(bytes).hash()
}

#[test]
fn a_ticket_is_good_for_sixty_seconds_and_once() {
    assert_eq!(TICKET_LIFETIME, Seconds(60));
    let mut tickets = Tickets::default();
    tickets.issue(hash(1), MARC, T).unwrap();
    assert_eq!(tickets.len(), 1);
    assert_eq!(tickets.redeem(&hash(1), T.plus(Seconds(59))), Some(MARC));
    assert!(tickets.is_empty());
    assert_eq!(tickets.redeem(&hash(1), T.plus(Seconds(59))), None, "used");
}

#[test]
fn an_expired_or_unknown_ticket_is_nothing_and_a_look_uses_it_up() {
    let mut tickets = Tickets::default();
    tickets.issue(hash(1), MARC, T).unwrap();
    assert_eq!(tickets.redeem(&hash(2), T), None, "never issued");
    assert_eq!(
        tickets.redeem(&hash(1), T.plus(Seconds(60))),
        None,
        "60 s is over"
    );
    assert_eq!(
        tickets.redeem(&hash(1), T),
        None,
        "the late look used it up"
    );
    tickets.issue(hash(3), MARC, T).unwrap();
    assert_eq!(tickets.drop_expired(T.plus(Seconds(59))), 0);
    assert_eq!(tickets.drop_expired(T.plus(Seconds(60))), 1);
    assert!(tickets.is_empty());
}

#[test]
fn an_accounts_oldest_ticket_goes_at_the_per_account_limit() {
    assert_eq!(TICKETS_PER_ACCOUNT_MAX, 64);
    let mut tickets = Tickets::default();
    for n in 0..=u32::try_from(TICKETS_PER_ACCOUNT_MAX).unwrap() {
        tickets.issue(hash(n), MARC, T).unwrap();
    }
    tickets.issue(hash(100_000), BEN, T).unwrap();
    assert_eq!(tickets.len(), TICKETS_PER_ACCOUNT_MAX + 1);
    assert_eq!(tickets.redeem(&hash(0), T), None, "the oldest went");
    assert_eq!(tickets.redeem(&hash(1), T), Some(MARC));
    assert_eq!(
        tickets.redeem(&hash(100_000), T),
        Some(BEN),
        "another account is not touched"
    );
}

#[test]
fn the_table_is_full_at_its_limit_unless_tickets_expired() {
    assert_eq!(TICKETS_MAX, 65_536);
    let mut tickets = Tickets::default();
    let mut n = 0_u32;
    let mut account = 0_u8;
    while tickets.len() < TICKETS_MAX {
        // Spread over accounts so the per-account limit does not act first.
        if n.is_multiple_of(1_000) {
            account += 1;
        }
        let id = AccountId([
            account,
            u8::try_from(n / 256 % 256).unwrap(),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ]);
        tickets.issue(hash(n), id, T).unwrap();
        n += 1;
    }
    assert_eq!(tickets.issue(hash(n), MARC, T), Err(TicketsFull));
    // 60 s later the old ones are dropped to make room.
    tickets.issue(hash(n), MARC, T.plus(Seconds(60))).unwrap();
    assert_eq!(tickets.len(), 1);
}

#[test]
fn retain_drops_the_tickets_of_an_account_that_may_not_act() {
    let mut tickets = Tickets::default();
    tickets.issue(hash(1), MARC, T).unwrap();
    tickets.issue(hash(2), BEN, T).unwrap();
    tickets.retain(|account| *account != MARC);
    assert_eq!(tickets.redeem(&hash(1), T), None);
    assert_eq!(tickets.redeem(&hash(2), T), Some(BEN));
}

/// Only the hash is held: the type has no accessor for a ticket's bytes, and the hash is the
/// SHA-256 of the 32 raw bytes.
#[test]
fn the_hash_is_the_sha256_of_the_raw_bytes() {
    let ticket = Secret([0x42; 32]);
    let expected = TokenHash(sha2::Sha256::digest([0x42_u8; 32]).into());
    assert_eq!(ticket.hash(), expected);
}
