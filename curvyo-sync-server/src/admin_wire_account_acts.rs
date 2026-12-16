//! The admin socket's account acts that create or remove an account: delete, its dry run, Allow
//! (ADR k68q note 2026-12-14 (b2), decision 4).

use curvyo_account_core::{AccountId, Reference};
use serde_json::{Map, Value, json};

use crate::admin_wire::{ErrorWord, Reply, Request};

/// The request of `command`, when it is one of ours: `account-rooms`, `account-delete` or
/// `allow`; `None` for any other command.
pub(super) fn parse(
    command: &str,
    object: &Map<String, Value>,
) -> Option<Result<Request, ErrorWord>> {
    let only = |allowed: &[&str]| {
        object
            .keys()
            .all(|k| allowed.contains(&k.as_str()))
            .then_some(())
            .ok_or(ErrorWord::Invalid)
    };
    let account = || {
        object
            .get("account")
            .and_then(Value::as_str)
            .and_then(AccountId::parse)
            .ok_or(ErrorWord::Invalid)
    };
    match command {
        "account-rooms" => {
            Some(only(&["command", "account"]).and_then(|()| account().map(Request::AccountRooms)))
        }
        "account-delete" => {
            Some(only(&["command", "account"]).and_then(|()| account().map(Request::AccountDelete)))
        }
        "allow" => Some(only(&["command", "ref"]).and_then(|()| {
            object
                .get("ref")
                .and_then(Value::as_str)
                .and_then(Reference::parse)
                .map(Request::Allow)
                .ok_or(ErrorWord::Invalid)
        })),
        _ => None,
    }
}

/// The line of one of our requests; `None` for any other.
pub(super) fn line(request: &Request) -> Option<Value> {
    Some(match request {
        Request::AccountRooms(account) => {
            json!({"command": "account-rooms", "account": account.to_string()})
        }
        Request::AccountDelete(account) => {
            json!({"command": "account-delete", "account": account.to_string()})
        }
        Request::Allow(reference) => json!({"command": "allow", "ref": reference.to_string()}),
        _ => return None,
    })
}

/// The line of one of our replies; `None` for any other.
pub(super) fn reply_line(reply: &Reply) -> Option<String> {
    let value = match reply {
        Reply::AccountRooms {
            account,
            name,
            rooms,
            backups,
        } => json!({"ok": true, "result": "account-rooms", "account": account, "name": name,
            "rooms": rooms, "backups": backups}),
        Reply::AccountDeleted {
            account,
            name,
            rooms,
            bytes,
            backups,
            failed,
        } => json!({"ok": true, "result": "account-deleted", "account": account, "name": name,
            "rooms": rooms, "bytes": bytes, "backups": backups, "failed": failed}),
        Reply::Allowed {
            account,
            name,
            provider,
        } => json!({"ok": true, "result": "allowed", "account": account, "name": name,
            "provider": provider}),
        _ => return None,
    };
    Some(value.to_string())
}

/// The reply of our `result` words.
pub(super) fn parse_result(result: &str, object: &Map<String, Value>) -> Option<Reply> {
    let text = |key: &str| Some(object.get(key)?.as_str()?.to_owned());
    let (account, name) = (text("account")?, text("name")?);
    match result {
        "account-rooms" => Some(Reply::AccountRooms {
            account,
            name,
            rooms: serde_json::from_value(object.get("rooms")?.clone()).ok()?,
            backups: serde_json::from_value(object.get("backups")?.clone()).ok()?,
        }),
        "account-deleted" => Some(Reply::AccountDeleted {
            account,
            name,
            rooms: object.get("rooms")?.as_u64()?,
            bytes: object.get("bytes")?.as_u64()?,
            backups: object.get("backups")?.as_u64()?,
            failed: object.get("failed")?.as_u64()?,
        }),
        "allowed" => Some(Reply::Allowed {
            account,
            name,
            provider: text("provider")?,
        }),
        _ => None,
    }
}
