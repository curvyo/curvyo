//! `specs/0177` criteria 52 and 58: Apply on this computer against a connector in this process
//! with two virtual controllers. The order of events decides, never the clock.
#![allow(clippy::unwrap_used)]

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use curvyo_connector_core::{ConfigEdit, Message, NetworkMachine, ReadOnlyCause, State};

use super::*;
use crate::connector::job_state;
use crate::connector_dial::test_links::logged_in;
use crate::connector_dial::tests::{Shop, pump};
use crate::connector_setup_view::SetupView;

#[cfg(target_os = "linux")]
#[path = "../../curvyo-connector-io/tests/common/grbl_sim/mod.rs"]
mod grbl_sim;
#[cfg(target_os = "linux")]
#[path = "../../curvyo-connector-io/tests/common/tcp_sim.rs"]
mod tcp_sim;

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

/// The states of the connection's machine from here on, up to `last`.
fn states_until(connection: &mut Connection, last: impl Fn(&State) -> bool) -> Vec<State> {
    let mut seen = Vec::new();
    loop {
        if let Message::Status { state, .. } = connection.recv_message(deadline()).unwrap()
            && seen.last() != Some(&state)
        {
            let end = last(&state);
            seen.push(state);
            if end {
                return seen;
            }
        }
    }
}

/// A port in front of the controller at `port`, and one message for each link opened there.
fn counted(port: u16) -> (u16, Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let front = listener.local_addr().unwrap().port();
    let (opened, links) = channel();
    std::thread::spawn(move || {
        for link in listener.incoming() {
            let link = link.unwrap();
            let machine = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let back = (machine.try_clone().unwrap(), link.try_clone().unwrap());
            std::thread::spawn(move || pump(back.0, back.1));
            std::thread::spawn(move || pump(link, machine));
            if opened.send(()).is_err() {
                return;
            }
        }
    });
    (front, links)
}

/// Criterion 58: B gets another connection while A holds a job. B's link opens once, A's is not
/// touched and its job finishes.
#[cfg(target_os = "linux")]
#[test]
fn c58_a_new_connection_of_one_machine_leaves_the_others_link_and_job_alone() {
    let shop = Shop::new(&["Laser", "Router"]);
    let sim = tcp_sim::TcpSim::start(grbl_sim::GrblSim::new(grbl_sim::SimConfig::default()));
    let (port, links) = counted(sim.port);
    let open = |address: &str| opened(&shop, address);
    let dir = shop.dir.path();
    let [a, b] = shop.machines[..] else {
        panic!("two machines");
    };
    let watch = |machine| {
        let mut link = opened(&shop, &shop.address()).unwrap();
        let status = link.pick(machine, deadline()).unwrap();
        (link, status)
    };
    let (mut laser, _) = watch(a);
    let sent = laser
        .send_job("job", &"G21\n".repeat(20), deadline())
        .unwrap();
    laser
        .send(&Message::Start {
            job_id: sent.job_id,
        })
        .unwrap();
    states_until(&mut laser, |s| *s == State::Running);
    // Held while B changes, so it cannot end before.
    laser.send(&Message::Pause).unwrap();
    states_until(&mut laser, |s| *s == State::Paused);

    let (settings, from) = form(read(dir, Some(b), &open));
    let wanted = LocalSettings {
        network: Some(NetworkMachine {
            host: "127.0.0.1".into(),
            port: u32::from(port),
        }),
        spindle: true,
        ..settings
    };
    let (after, _) = form(apply(dir, "laptop", &from, &wanted, &open));
    assert_eq!(after.network, wanted.network);
    links.recv_timeout(Duration::from_secs(20)).unwrap();

    // The machine with the job refuses a change of itself, whichever row it is.
    let (settings, from) = form(read(dir, Some(a), &open));
    let home = LocalSettings {
        require_home: true,
        ..settings
    };
    let refused = apply(dir, "laptop", &from, &home, &open);
    assert!(matches!(refused, SetupAnswer::Busy { .. }), "{refused:?}");

    laser.send(&Message::Resume { skip_addons: false }).unwrap();
    let rest = states_until(&mut laser, |s| matches!(s, State::Done { .. }));
    assert!(!rest.contains(&State::NoController), "{rest:?}");
    let (mut router, status) = watch(b);
    if job_state(&status) != State::Idle {
        states_until(&mut router, |s| *s == State::Idle);
    }
    assert!(links.try_recv().is_err(), "B's link was opened once");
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
