//! The virtual Duet on a TCP port (`specs/bkdk-canonical-machine-interface` S3j-C13, ADR fmbs):
//! prints where it listens, then answers the Duet's web interface (`rr_connect`, `rr_upload`,
//! `rr_download`, `rr_gcode`, `rr_reply`, `rr_model`) as a double of the documented protocol, not
//! firmware, until stopped. Run the connector with `kind = "duet-http"`, `host = "127.0.0.1"` and
//! the printed port. By default its clock runs as fast as the host allows; `--real-time` runs it
//! at the wall clock for the demo; `--error-at-line <n>` answers the n-th line of the next file
//! with an `Error:` reply; `--unhomed` reports the axes as not homed; `--close` closes the
//! connection after every answer (the other transport mode). Not part of the shipped connector.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use std::io::{ErrorKind, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::thread::sleep;
use std::time::{Duration, Instant};

use curvyo_connector_core::virtual_duet::VirtualDuet;

/// The machine time one read lets pass when the clock runs fast.
const FAST_STEP_S: f64 = 0.05;

fn log_moves(board: &VirtualDuet, logged: &mut usize) {
    for m in board.executed().iter().skip(*logged) {
        println!(
            "move to X{:.3} Y{:.3} Z{:.3} at {:.2} s",
            m.target[0],
            m.target[1],
            m.target[2],
            m.at.get()
        );
    }
    *logged = board.executed().len();
}

/// Serves one connection until it or the board closes it.
fn serve(
    mut stream: TcpStream,
    board: &mut VirtualDuet,
    real_time: bool,
    last: &mut Instant,
    logged: &mut usize,
) {
    stream
        .set_read_timeout(Some(Duration::from_millis(2)))
        .expect("a read timeout");
    board.accept();
    let mut buf = [0_u8; 4096];
    loop {
        let n = match stream.read(&mut buf) {
            Ok(0) => return,
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => 0,
            Err(_) => return,
        };
        board.receive(&buf[..n]);
        let out = board.advance(step(real_time, last));
        log_moves(board, logged);
        if !out.is_empty() && stream.write_all(&out).is_err() {
            return;
        }
        if board.closed() {
            return;
        }
    }
}

fn step(real_time: bool, last: &mut Instant) -> f64 {
    let now = Instant::now();
    let seconds = if real_time {
        (now - *last).as_secs_f64()
    } else {
        FAST_STEP_S
    };
    *last = now;
    seconds
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let flag = |name: &str| args.iter().any(|a| a == name);
    let real_time = flag("--real-time");
    let port = value("--tcp").map_or(8080, |p| p.parse::<u16>().expect("--tcp takes a port"));
    let mut board = VirtualDuet::new(!flag("--close"));
    println!(
        "Clock: {}",
        if real_time {
            "real time"
        } else {
            "as fast as the host allows"
        }
    );
    if let Some(n) = value("--error-at-line") {
        board.script_error_at_line(
            n.parse::<usize>()
                .expect("--error-at-line takes a line number"),
        );
        println!("An Error reply answers line {n} of the next file");
    }
    if flag("--unhomed") {
        board.set_unhomed();
        println!("The axes report not homed");
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port is free");
    listener
        .set_nonblocking(true)
        .expect("a non-blocking listener");
    println!("Virtual Duet on 127.0.0.1:{port}");
    let mut last = Instant::now();
    let mut logged = 0;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).expect("a blocking stream");
                serve(stream, &mut board, real_time, &mut last, &mut logged);
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                // No client: a running file goes on (the board's own clock).
                board.advance(step(real_time, &mut last));
                log_moves(&board, &mut logged);
                sleep(Duration::from_millis(2));
            }
            Err(e) => panic!("accept: {e}"),
        }
    }
}
