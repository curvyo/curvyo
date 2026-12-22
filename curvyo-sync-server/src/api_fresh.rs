//! The callbacks of the fresh sign-ins (ADR k68q decision 8 item 6, criteria 32d and 36): the
//! identity of a sign-in within 300 s, or none when it was not fresh, goes to the accounts task,
//! which acts only for the account's own identity.
//!
//! Four acts take a fresh sign-in: Delete my account (`#delete=`), Start over (`#start-over=`),
//! Delete old cloud space (`#delete-old=`) and Start in this browser (`#found=`). None of them gives
//! the browser a new session.

use std::net::IpAddr;

use curvyo_account_core::audit::FreshAct;
use curvyo_account_core::transaction::Intent;
use curvyo_account_core::{AccountId, ProviderId, TokenHash};

use crate::accounts_delete::{Confirm, DeleteAnswer, Who};
use crate::accounts_old_space::{OldSpaceAnswer, OldSpaceConfirm};
use crate::accounts_signin::Message;
use crate::api::ask;
use crate::api_oidc::Outcome;
use crate::routes::AppState;

/// Hands the fresh sign-in of `intent`, which `session` started, to the accounts task; `Incomplete` for an intent that is
/// not fresh (never reached: the caller checks).
pub(crate) async fn confirm(
    state: &AppState,
    source: IpAddr,
    (intent, provider, session): (Intent, ProviderId, Option<TokenHash>),
    who: Who,
) -> Outcome {
    let (act, account) = match intent {
        Intent::Delete(account) => {
            return delete(state, source, (account, provider), who).await;
        }
        Intent::StartOver(account) => (FreshAct::StartOver, account),
        Intent::DeleteOld(account) => (FreshAct::DeleteOld, account),
        Intent::Found(account) => (FreshAct::Found, account),
        Intent::SignIn | Intent::App { .. } => return Outcome::Incomplete,
    };
    let confirm = |reply| {
        Message::OldSpaceConfirm(OldSpaceConfirm {
            act,
            account,
            provider,
            session,
            source,
            who,
            reply,
        })
    };
    match ask(state, confirm).await {
        Some(OldSpaceAnswer::Done) if act == FreshAct::DeleteOld => Outcome::Deleted,
        Some(OldSpaceAnswer::Done) => Outcome::Done,
        Some(OldSpaceAnswer::OtherAccount) => Outcome::OtherAccount,
        Some(OldSpaceAnswer::NotFresh) => Outcome::NotFresh,
        Some(OldSpaceAnswer::Linked) => Outcome::Linked,
        Some(OldSpaceAnswer::Full) => Outcome::Full,
        Some(OldSpaceAnswer::Failed) => Outcome::Failed,
        None => Outcome::Incomplete,
    }
}

/// Delete my account: the accounts task deletes only for the account's own identity.
async fn delete(
    state: &AppState,
    source: IpAddr,
    (account, provider): (AccountId, ProviderId),
    who: Who,
) -> Outcome {
    let answer = ask(state, |reply| {
        Message::DeleteConfirm(Confirm {
            account,
            provider,
            source,
            who,
            reply,
        })
    })
    .await;
    match answer {
        Some(DeleteAnswer::Deleted) => Outcome::Deleted,
        Some(DeleteAnswer::OtherAccount) => Outcome::OtherAccount,
        Some(DeleteAnswer::NotFresh) => Outcome::NotFresh,
        Some(DeleteAnswer::Failed) => Outcome::Failed,
        None => Outcome::Incomplete,
    }
}

/// The key of the return fragment of a sign-in that is `intent` for.
pub(crate) fn fragment_key(intent: Intent) -> &'static str {
    match intent {
        Intent::SignIn | Intent::App { .. } => "signin",
        Intent::Delete(_) => "delete",
        Intent::StartOver(_) => "start-over",
        Intent::DeleteOld(_) => "delete-old",
        Intent::Found(_) => "found",
    }
}
