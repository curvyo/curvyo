//! The admin socket's long lists, one page at a time, and the size every reply stays within.
//!
//! A reply is one line. The command reads at most [`REPLY_MAX`] bytes of it, so no list may be
//! sent whole: `accounts` (up to 10,000 accounts, `ACCOUNTS_MAX`) and `rooms` (no stated limit)
//! answer at most [`ACCOUNTS_PAGE`] and [`ROOMS_PAGE`] rows, and the next request names the last
//! row it has (`after`). A page that holds fewer rows than the page size is the last one. The
//! sizes are arithmetic, not hope: a worst-case row times the page plus the envelope is below
//! the cap (`const` assertions here, a test of the worst-case row in `admin_wire_tests.rs`).

use curvyo_account_core::{AccountId, Day};
use curvyo_sync_core::RoomId;
use serde_json::{Map, Value, json};

use crate::admin_wire::{AccountRow, ErrorWord, Request, RoomRow};
use crate::store::{room_from_hex, room_hex};

/// The most bytes of one reply line the command reads (and so the most the server may send in
/// one reply): 1 MiB.
pub(crate) const REPLY_MAX: usize = 1 << 20;
/// The rows of one `accounts` page.
pub(crate) const ACCOUNTS_PAGE: usize = 500;
/// The rows of one `rooms` page.
pub(crate) const ROOMS_PAGE: usize = 1_000;
/// The most bytes one `accounts` row takes as JSON: 32 + 32 + a 255-byte name that is all
/// escapes at worst + two days + five numbers + the keys, rounded up.
pub(crate) const ACCOUNT_ROW_MAX: usize = 1_024;
/// The most bytes one `rooms` row takes as JSON (with a connector's `online_since`).
pub(crate) const ROOM_ROW_MAX: usize = 320;
/// The envelope of a page (`{"ok":true,"accounts":[` and the end) with room to spare.
pub(crate) const REPLY_FRAME: usize = 4_096;

const _: () = assert!(ACCOUNTS_PAGE * ACCOUNT_ROW_MAX + REPLY_FRAME <= REPLY_MAX);
const _: () = assert!(ROOMS_PAGE * ROOM_ROW_MAX + REPLY_FRAME <= REPLY_MAX);

/// The last `rooms` row a page ended with: the next page follows it. Pages are by room id, which
/// no write changes; the command sorts by activity after it has joined the pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RoomCursor {
    pub(crate) room: RoomId,
}

/// The last `accounts` row a page ended with: the next page follows it (by creation day, then id).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AccountCursor {
    pub(crate) created: Day,
    pub(crate) account: AccountId,
}

/// A `rooms` request: the first page, or the one after a cursor.
pub(super) fn parse_rooms(object: &Map<String, Value>) -> Result<Request, ErrorWord> {
    keys_ok(object)?;
    let Some(after) = object.get("after") else {
        return Ok(Request::Rooms);
    };
    let after = after.as_object().ok_or(ErrorWord::Invalid)?;
    if !after.keys().all(|k| k == "room") {
        return Err(ErrorWord::Invalid);
    }
    let room = after
        .get("room")
        .and_then(Value::as_str)
        .and_then(room_from_hex)
        .ok_or(ErrorWord::Invalid)?;
    Ok(Request::RoomsAfter(RoomCursor { room }))
}

/// An `accounts` request: the first page, or the one after a cursor.
pub(super) fn parse_accounts(object: &Map<String, Value>) -> Result<Request, ErrorWord> {
    keys_ok(object)?;
    let Some(after) = object.get("after") else {
        return Ok(Request::Accounts);
    };
    let after = after.as_object().ok_or(ErrorWord::Invalid)?;
    if !after.keys().all(|k| k == "created" || k == "account") {
        return Err(ErrorWord::Invalid);
    }
    let created = after
        .get("created")
        .and_then(Value::as_str)
        .and_then(Day::parse)
        .ok_or(ErrorWord::Invalid)?;
    let account = after
        .get("account")
        .and_then(Value::as_str)
        .and_then(AccountId::parse)
        .ok_or(ErrorWord::Invalid)?;
    Ok(Request::AccountsAfter(AccountCursor { created, account }))
}

fn keys_ok(object: &Map<String, Value>) -> Result<(), ErrorWord> {
    if object.keys().all(|k| k == "command" || k == "after") {
        Ok(())
    } else {
        Err(ErrorWord::Invalid)
    }
}

/// The line of a request for a page after a cursor; `None` for any other.
pub(super) fn line(request: &Request) -> Option<Value> {
    Some(match request {
        Request::RoomsAfter(cursor) => json!({
            "command": "rooms",
            "after": {"room": room_hex(cursor.room)}
        }),
        Request::AccountsAfter(cursor) => json!({
            "command": "accounts",
            "after": {"created": cursor.created.to_string(), "account": cursor.account.to_string()}
        }),
        _ => return None,
    })
}

/// The rows of one `rooms` page: the first `page` of `ids` after `after` in id order, each read
/// by `row_of` (which reads the file times, so only this page's rooms are read). A room that
/// `row_of` cannot describe is left out.
pub(crate) fn rooms_page(
    mut ids: Vec<RoomId>,
    after: Option<RoomCursor>,
    page: usize,
    mut row_of: impl FnMut(RoomId) -> Option<RoomRow>,
) -> Vec<RoomRow> {
    ids.sort_by_key(|id| room_hex(*id));
    let after = after.map(|c| room_hex(c.room));
    ids.into_iter()
        .filter(|id| after.as_ref().is_none_or(|a| room_hex(*id) > *a))
        .take(page)
        .filter_map(&mut row_of)
        .collect()
}

/// Orders joined `rooms` pages for show: newest activity first, then the id.
pub(crate) fn rooms_by_activity(rows: &mut [RoomRow]) {
    rows.sort_by(|a, b| {
        b.last_activity
            .cmp(&a.last_activity)
            .then(a.room.cmp(&b.room))
    });
}

/// The page of `rows` (by creation day, then id) after `after`.
pub(crate) fn accounts_page(
    rows: Vec<AccountRow>,
    after: Option<AccountCursor>,
) -> Vec<AccountRow> {
    let after = after.map(|c| (c.created.to_string(), c.account.to_string()));
    rows.into_iter()
        .filter(|r| {
            after
                .as_ref()
                .is_none_or(|(created, account)| (&r.created, &r.account) > (created, account))
        })
        .take(ACCOUNTS_PAGE)
        .collect()
}

/// The cursor after the last row of a full `rooms` page; `None` when the page was the last.
pub(crate) fn rooms_next(rows: &[RoomRow]) -> Option<RoomCursor> {
    let last = rows.last().filter(|_| rows.len() == ROOMS_PAGE)?;
    Some(RoomCursor {
        room: room_from_hex(&last.room)?,
    })
}

/// The cursor after the last row of a full `accounts` page; `None` when the page was the last.
pub(crate) fn accounts_next(rows: &[AccountRow]) -> Option<AccountCursor> {
    let last = rows.last().filter(|_| rows.len() == ACCOUNTS_PAGE)?;
    Some(AccountCursor {
        created: Day::parse(&last.created)?,
        account: AccountId::parse(&last.account)?,
    })
}
