//! A fake HPGL cutter on a pseudo-terminal (`specs/0159` criterion 100 a, like `grbl_virtual`):
//! prints the slave's path, then records every byte the connector writes, sends XOFF each time
//! `--xoff-after <bytes>` (default 256) arrived and XON after `--hold-ms <ms>` (default 200) of its
//! own clock, which advances by the time between two reads of the port. With `--record <file>`
//! every byte is appended to that file. Run the connector with `connector.toml` `[controller]
//! kind = "hpgl-serial"`, `port` = the printed path, `flow_control = "xon-xoff"`. Not part of the
//! shipped connector; Linux and macOS.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

#[cfg(unix)]
#[path = "../tests/common/hpgl_fake.rs"]
mod hpgl_fake;

#[cfg(not(unix))]
fn main() {
    eprintln!("hpgl_fake needs a pseudo-terminal (Linux or macOS)");
}

#[cfg(unix)]
fn main() {
    use std::io::{Read as _, Write as _};
    use std::time::{Duration, Instant};

    use serialport::{SerialPort as _, TTYPort};

    let args: Vec<String> = std::env::args().collect();
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let xoff_after: usize = value("--xoff-after").map_or(256, |v| {
        v.parse().expect("--xoff-after takes a number of bytes")
    });
    let hold_ms: u64 = value("--hold-ms").map_or(200, |v| {
        v.parse().expect("--hold-ms takes a number of milliseconds")
    });
    let mut record = value("--record").map(|path| {
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("{path}: {e}"))
    });
    let (mut master, slave) = TTYPort::pair().expect("a pseudo-terminal pair");
    let path = slave.name().expect("the slave's path");
    drop(slave);
    println!("Fake HPGL cutter on {path}");
    println!("XOFF after {xoff_after} bytes, XON after {hold_ms} ms");
    master
        .set_timeout(Duration::from_millis(2))
        .expect("a read timeout");
    let mut fake = hpgl_fake::HpglFake::new(xoff_after, Duration::from_millis(hold_ms));
    let mut buf = [0_u8; 512];
    let mut last = Instant::now();
    let mut holds = 0;
    loop {
        let n = master.read(&mut buf).unwrap_or(0);
        if let (Some(file), true) = (record.as_mut(), n > 0) {
            file.write_all(&buf[..n]).expect("the record file");
        }
        let now = Instant::now();
        let mut out = fake.receive(&buf[..n]);
        out.extend(fake.advance(now - last));
        last = now;
        if !out.is_empty() {
            let _ = master.write_all(&out);
        }
        if fake.holds != holds {
            holds = fake.holds;
            println!("{} bytes received, XOFF {holds}", fake.received.len());
        }
    }
}
