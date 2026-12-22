//! Criterion 133 b, c and e: a confirmed fresh act is the session's own, for that act, once, and
//! within 300 s.

use curvyo_account_core::audit::FreshAct;
use curvyo_account_core::confirmed::{CONFIRMED_LIFETIME, Confirmations};
use curvyo_account_core::{Seconds, TokenHash, UnixTime};

const NOW: UnixTime = UnixTime(1_797_235_200);
const ADA: TokenHash = TokenHash([1; 32]);
const BOB: TokenHash = TokenHash([2; 32]);

fn confirmed() -> Confirmations {
    let mut held = Confirmations::default();
    held.insert(ADA, FreshAct::Found, NOW);
    held
}

#[test]
fn a_confirmation_is_given_once() {
    let mut held = confirmed();
    assert!(held.take(&ADA, FreshAct::Found, NOW));
    assert!(!held.take(&ADA, FreshAct::Found, NOW));
}

#[test]
fn another_session_or_another_act_gets_none_and_uses_nothing_up() {
    let mut held = confirmed();
    assert!(!held.take(&BOB, FreshAct::Found, NOW));
    assert!(!held.take(&ADA, FreshAct::StartOver, NOW));
    assert!(held.take(&ADA, FreshAct::Found, NOW));
}

#[test]
fn it_ends_at_300_seconds() {
    assert_eq!(CONFIRMED_LIFETIME, Seconds(300));
    assert!(confirmed().take(&ADA, FreshAct::Found, NOW.plus(Seconds(299))));
    assert!(!confirmed().take(&ADA, FreshAct::Found, NOW.plus(Seconds(300))));
}

#[test]
fn a_session_holds_one_the_last_one_confirmed() {
    let mut held = confirmed();
    held.insert(ADA, FreshAct::StartOver, NOW.plus(Seconds(1)));
    assert!(!held.take(&ADA, FreshAct::Found, NOW.plus(Seconds(1))));
    assert!(held.take(&ADA, FreshAct::StartOver, NOW.plus(Seconds(1))));
}

#[test]
fn a_new_confirmation_drops_the_expired_ones_of_every_session() {
    let mut held = confirmed();
    held.insert(BOB, FreshAct::Found, NOW.plus(Seconds(300)));
    assert!(!format!("{held:?}").contains(&format!("{ADA:?}")));
    assert!(held.take(&BOB, FreshAct::Found, NOW.plus(Seconds(300))));
}
