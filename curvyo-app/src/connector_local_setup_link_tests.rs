//! `specs/0177` criterion 58: Apply on this computer while another machine runs a job, against
//! two virtual controllers. Linux only, as the simulator's socket is.

use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use curvyo_connector_core::{Message, NetworkMachine, State};

use super::*;
use crate::connector::job_state;
use crate::connector_dial::tests::pump;

#[path = "../../curvyo-connector-io/tests/common/grbl_sim/mod.rs"]
mod grbl_sim;
#[path = "../../curvyo-connector-io/tests/common/tcp_sim.rs"]
mod tcp_sim;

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
