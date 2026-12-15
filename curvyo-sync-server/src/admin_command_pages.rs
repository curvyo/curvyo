//! Reads a long list of the admin socket page by page: the command never asks for more than one
//! page's reply at once (`admin_wire_pages.rs`), so `accounts`, the account prefix and the
//! ACCOUNT column of `rooms` work at the account limit and at any number of rooms.

use std::path::Path;

use super::{Failure, exchange};
use crate::admin_wire::{AccountRow, Reply, Request, RoomRow};
use crate::admin_wire_pages::{accounts_next, rooms_by_activity, rooms_next};

/// Every account, by creation day then id.
pub(super) fn accounts(data: &Path) -> Result<Vec<AccountRow>, Failure> {
    let mut all = Vec::new();
    let mut request = Request::Accounts;
    loop {
        let Reply::Accounts(rows) = exchange(data, request)? else {
            return Err(Failure::Broken);
        };
        let next = accounts_next(&rows);
        all.extend(rows);
        match next {
            Some(cursor) => request = Request::AccountsAfter(cursor),
            None => return Ok(all),
        }
    }
}

/// Every room, newest activity first.
pub(super) fn rooms(data: &Path) -> Result<Vec<RoomRow>, Failure> {
    let mut all = Vec::new();
    let mut request = Request::Rooms;
    loop {
        let Reply::Rooms(rows) = exchange(data, request)? else {
            return Err(Failure::Broken);
        };
        let next = rooms_next(&rows);
        all.extend(rows);
        if let Some(cursor) = next {
            request = Request::RoomsAfter(cursor);
        } else {
            rooms_by_activity(&mut all);
            return Ok(all);
        }
    }
}
