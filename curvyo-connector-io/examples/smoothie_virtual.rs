//! The virtual Smoothieware on a pseudo-terminal or a TCP port (`specs/bkdk-canonical-machine-interface`
//! S3j-C9, ADR fmbs): prints where it listens, then answers as a Smoothie board (a double of the
//! documented protocol, not firmware) until stopped. Run the connector with
//! `kind = "smoothie-serial"` and the printed path, or `kind = "smoothie-tcp"` with `--tcp <port>`.
//! By default its clock runs as fast as the host allows; `--real-time` runs it at the wall clock
//! for the demo; every move it ran is printed as it ends, a laser move also as `burn to X Y at S` with its power as a fraction; `--error-at-line <n>` answers the n-th line it gets (from 1) with an `error`.
//! Not part of the shipped connector; Linux and macOS.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

#[cfg(not(unix))]
fn main() {
    eprintln!("smoothie_virtual needs a pseudo-terminal (Linux or macOS)");
}

#[cfg(unix)]
fn main() {
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use curvyo_connector_core::virtual_smoothie::VirtualSmoothie;
    use serialport::{SerialPort as _, TTYPort};

    /// The machine time one read lets pass when the clock runs fast.
    const FAST_STEP_S: f64 = 0.05;
    const CONFIG: &str = "# Smoothie config\nalpha_steps_per_mm 80\nbeta_steps_per_mm 80\n\
                          gamma_steps_per_mm 1600\nplanner_queue_size 32\n";

    /// One link: read what came, write what to send; `false` once it is gone.
    trait Link {
        fn read(&mut self, buf: &mut [u8]) -> Option<usize>;
        fn write(&mut self, bytes: &[u8]) -> bool;
    }
    struct Pty(TTYPort);
    impl Link for Pty {
        fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
            Some(self.0.read(buf).unwrap_or(0))
        }
        fn write(&mut self, bytes: &[u8]) -> bool {
            let _ = self.0.write_all(bytes);
            true
        }
    }
    struct Tcp(std::net::TcpStream);
    impl Link for Tcp {
        fn read(&mut self, buf: &mut [u8]) -> Option<usize> {
            match self.0.read(buf) {
                Ok(0) => None,
                Ok(n) => Some(n),
                Err(_) => Some(0),
            }
        }
        fn write(&mut self, bytes: &[u8]) -> bool {
            self.0.write_all(bytes).is_ok()
        }
    }

    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let real_time = args.iter().any(|a| a == "--real-time");
    let error_at = value("--error-at-line").map(|n| {
        n.parse::<usize>()
            .expect("--error-at-line takes a line number")
    });
    let tcp = value("--tcp").map(|p| p.parse::<u16>().expect("--tcp takes a port"));
    println!(
        "Clock: {}",
        if real_time {
            "real time"
        } else {
            "as fast as the host allows"
        }
    );
    let mut board = VirtualSmoothie::new(CONFIG);
    if let Some(line) = error_at {
        board.script_error_at_line(line);
        println!("An error answers line {line}");
    }
    let mut link: Box<dyn Link> = if let Some(port) = tcp {
        let listener = TcpListener::bind(("127.0.0.1", port)).expect("the port is free");
        println!("Virtual Smoothieware on 127.0.0.1:{port}");
        let (stream, _) = listener.accept().expect("a connection");
        stream
            .set_read_timeout(Some(Duration::from_millis(2)))
            .expect("a read timeout");
        Box::new(Tcp(stream))
    } else {
        let (mut master, slave) = TTYPort::pair().expect("a pseudo-terminal pair");
        let path = slave.name().expect("the slave's path");
        drop(slave);
        println!("Virtual Smoothieware on {path}");
        master
            .set_timeout(Duration::from_millis(2))
            .expect("a read timeout");
        Box::new(Pty(master))
    };
    let mut buf = [0_u8; 512];
    let mut last = Instant::now();
    let mut logged = 0;
    loop {
        let Some(n) = link.read(&mut buf) else {
            println!("The link closed");
            return;
        };
        board.receive(&buf[..n]);
        let now = Instant::now();
        let step = if real_time {
            (now - last).as_secs_f64()
        } else {
            FAST_STEP_S
        };
        last = now;
        let out = board.advance(step);
        for m in board.executed.iter().skip(logged) {
            println!(
                "move to X{:.3} Y{:.3} Z{:.3} at {:.2} s",
                m.target[0],
                m.target[1],
                m.target[2],
                m.at.get()
            );
            if let Some(power) = m.power {
                println!(
                    "burn to X{:.3} Y{:.3} at S{power:.3}",
                    m.target[0], m.target[1]
                );
            }
        }
        logged = board.executed.len();
        if !out.is_empty() && !link.write(&out) {
            println!("The link closed");
            return;
        }
    }
}
