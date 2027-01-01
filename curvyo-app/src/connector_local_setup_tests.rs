//! `specs/0177` criteria 50, 52 and 58: Apply on this computer against a connector in this
//! process. The order of events decides, never the clock.
#![allow(clippy::unwrap_used)]

use std::time::{Duration, Instant};

use curvyo_connector_core::{ConfigEdit, Message, ReadOnlyCause};

use super::*;
use crate::connector_dial::test_links::logged_in;
use crate::connector_dial::tests::Shop;
use crate::connector_setup_view::SetupView;

#[cfg(target_os = "linux")]
#[path = "connector_local_setup_link_tests.rs"]
mod link_tests;

fn deadline() -> Instant {
    Instant::now() + Duration::from_secs(20)
}

fn opened(shop: &Shop, address: &str) -> Result<Connection, LinkError> {
    logged_in(address, 0, &shop.record, &|_| {}).map_err(LinkError::from)
}

fn form(answer: SetupAnswer) -> (LocalSettings, SetupRead) {
    match answer {
        SetupAnswer::Shown {
            view: SetupView::Form { settings, from, .. },
        } => (*settings, *from),
        other => panic!("{other:?}"),
    }
}

/// Criterion 58: a connector that holds the lock and does not answer fails the Apply; once it has
/// stopped, the lock is free and the file takes the edit.
#[test]
fn c58_the_lock_decides_between_the_connector_and_the_file() {
    let shop = Shop::new(&["Laser", "Router"]);
    let dir = shop.dir.path();
    let file = || std::fs::read(dir.join("connector.toml")).unwrap();
    let (settings, from) = form(read(dir, Some(shop.machines[1]), &|a| opened(&shop, a)));
    let wanted = LocalSettings {
        require_home: true,
        ..settings
    };
    let before = file();
    let silent = |_: &str| Err(LinkError::TimedOut);
    let answer = apply(dir, "laptop", &from, &wanted, &silent);
    assert_eq!(failed(LinkError::TimedOut), answer);
    assert_eq!(file(), before, "never beside a running connector");

    shop.server.close();
    // Its lock goes with the server.
    let Shop { server, dir, .. } = shop;
    drop(server);
    let nobody = |_: &str| -> Result<Connection, LinkError> { panic!("nothing is dialled") };
    let (after, _) = form(apply(dir.path(), "laptop", &from, &wanted, &nobody));
    assert!(after.require_home);
    let config = config_file::load(dir.path()).unwrap().unwrap();
    assert!(!config.machines[0].require_home && config.machines[1].require_home);
}

/// Criteria 52, 58: an app without a pairing reads the machine's rows and cannot apply.
#[test]
fn c52_an_app_that_is_not_paired_reads_text() {
    let shop = Shop::new(&["Laser", "Router"]);
    let nobody = |_: &str| Err(LinkError::NotPaired);
    let answer = read(shop.dir.path(), Some(shop.machines[1]), &nobody);
    let SetupAnswer::Shown {
        view: SetupView::Text { cause, rows, .. },
    } = answer
    else {
        panic!("{answer:?}");
    };
    assert_eq!(cause, ReadOnlyCause::OwnerNeeded);
    assert_eq!(rows[0].value, "Router");
}

/// Criterion 50: the machine was removed elsewhere since the form was read.
#[test]
fn c50_a_removed_machine_refuses_the_whole_apply() {
    let shop = Shop::new(&["Laser", "Router"]);
    let open = |address: &str| opened(&shop, address);
    let dir = shop.dir.path();
    let id = shop.machines[1];
    let (settings, from) = form(read(dir, Some(id), &open));
    let edits = vec![ConfigEdit::Remove { id }];
    let answer = open(&shop.address())
        .unwrap()
        .request(&Message::EditConfig { edits }, deadline());
    assert!(matches!(answer, Ok(Message::ConfigApplied { .. })));
    let wanted = LocalSettings {
        name: Some("Mine".into()),
        require_home: true,
        ..settings
    };
    let answer = apply(dir, "laptop", &from, &wanted, &open);
    assert_eq!(answer, SetupAnswer::Changed);
    let config = shop.server.config().unwrap();
    assert_eq!((config.name.as_str(), config.machines.len()), ("Shop", 1));
    // What is left is the connector's part (UX notes 6.1).
    let (_, from) = form(read(dir, Some(id), &open));
    assert_eq!(from.machine, None);
}
