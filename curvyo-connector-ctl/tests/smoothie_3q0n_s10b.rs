//! `specs/3q0n` slice 10b: `curvyoctl settings` on a Smoothieware machine acts on `smoothie:` keys
//! with the same rules and the review (key, old, new) before the write. The board is a thread on a
//! local socket that answers the console lines the connector sends; those words are unverified
//! until the machine simulator (issue 58) shows them.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Computer, computer, connector};

const CONFIG: &str = "# board\nalpha_steps_per_mm 80 # x\nacceleration 3000\nalpha_step_pin 2.0\nbeta_steps_per_mm 80\n";

const OUT_OF_RANGE: &str = "alpha_steps_per_mm 0\nacceleration 3000\n";

type Shared = Arc<Mutex<(String, Vec<String>)>>;

/// A board on a local socket: its config text and the lines it was sent.
fn board(config: &str) -> (u16, Shared) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let state: Shared = Arc::new(Mutex::new((config.to_owned(), Vec::new())));
    let shared = Arc::clone(&state);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let state = Arc::clone(&shared);
            std::thread::spawn(move || {
                let mut pending = Vec::new();
                let mut buf = [0_u8; 512];
                while let Ok(n) = stream.read(&mut buf) {
                    if n == 0 {
                        return;
                    }
                    pending.extend_from_slice(&buf[..n]);
                    while let Some(at) = pending.iter().position(|b| *b == b'\n') {
                        let line: Vec<u8> = pending.drain(..=at).collect();
                        let line = String::from_utf8(line).unwrap().trim_end().to_owned();
                        let mut guard = state.lock().unwrap();
                        guard.1.push(line.clone());
                        let words: Vec<&str> = line.split(' ').collect();
                        let reply = match words.as_slice() {
                            ["cat", _] => format!("{}ok\r\n", guard.0),
                            ["config-set", "sd", k, v] => {
                                let lines: Vec<String> = guard
                                    .0
                                    .lines()
                                    .map(|l| {
                                        if l.split(' ').next() == Some(k) {
                                            l.replacen(l.split(' ').nth(1).unwrap(), v, 1)
                                        } else {
                                            l.to_owned()
                                        }
                                    })
                                    .collect();
                                guard.0 = lines.join("\n") + "\n";
                                "ok\r\n".to_owned()
                            }
                            ["config-get", "sd", k] => {
                                let v = guard
                                    .0
                                    .lines()
                                    .find(|l| l.split(' ').next() == Some(k))
                                    .and_then(|l| l.split(' ').nth(1))
                                    .unwrap_or("?")
                                    .to_owned();
                                format!("{k} is set to {v}\r\nok\r\n")
                            }
                            _ => String::new(),
                        };
                        drop(guard);
                        let _ = stream.write_all(reply.as_bytes());
                    }
                }
            });
        }
    });
    (port, state)
}

fn rig() -> (common::Connector, Computer, Shared) {
    rig_with(CONFIG)
}

fn rig_with(config: &str) -> (common::Connector, Computer, Shared) {
    let connector = connector();
    let mut marc = computer("marc-laptop");
    let (port, state) = board(config);
    std::fs::write(
        &marc.config,
        format!(
            "format = 9\nname = \"laser\"\nowner = \"Marc\"\n\n[controller]\nkind = \"smoothie-tcp\"\nhost = \"127.0.0.1\"\nport = {port}\n"
        ),
    )
    .unwrap();
    marc.setup(&connector);
    // The link to the board comes up on its own thread: ask until the settings read.
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        let ran = marc.run(&["settings", "get", "smoothie:acceleration"]);
        if ran.code == 0 {
            break;
        }
        assert!(Instant::now() < until, "the board never answered: {ran:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
    (connector, marc, state)
}

#[test]
fn s10b_c02_get_prints_the_rows_and_export_writes_the_config_text() {
    let (_connector, mut marc, _board) = rig();
    let all = marc.ok(&["settings", "get"]);
    assert!(all.contains("smoothie:alpha_steps_per_mm=80\n"), "{all}");
    assert!(all.contains("smoothie:alpha_step_pin=2.0\n"), "{all}");
    assert_eq!(
        marc.ok(&["settings", "get", "smoothie:acceleration"]),
        "smoothie:acceleration=3000\n"
    );
    let out = marc.home.path().join("copy.txt");
    marc.ok(&["settings", "export", "-f", out.to_str().unwrap()]);
    assert_eq!(std::fs::read_to_string(out).unwrap(), CONFIG);
}

#[test]
fn s10b_c02_set_without_yes_prints_key_old_new_and_sends_no_key() {
    let (connector, mut marc, board) = rig();
    let shown = marc.ok(&["settings", "set", "smoothie:acceleration=2500"]);
    assert!(
        shown.contains("smoothie:acceleration: 3000 -> 2500\n"),
        "{shown}"
    );
    assert!(
        shown.contains("Not written. Add --yes to write it."),
        "{shown}"
    );
    assert!(
        !board
            .lock()
            .unwrap()
            .1
            .iter()
            .any(|l| l.starts_with("config-set"))
    );
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
    let done = marc.ok(&["settings", "set", "smoothie:acceleration=2500", "--yes"]);
    assert!(done.contains("smoothie:acceleration: written"), "{done}");
    assert!(board.lock().unwrap().0.contains("acceleration 2500"));
    let backups: Vec<_> = std::fs::read_dir(curvyo_connector_io::machine_dir::path_of(
        connector.dir.path(),
        "backups",
    ))
    .unwrap()
    .collect();
    assert_eq!(backups.len(), 1);
    let log = std::fs::read_to_string(connector.dir.path().join("admin.log")).unwrap();
    assert!(
        log.contains("smoothie:acceleration") && log.contains("3000 -> 2500"),
        "{log}"
    );
    // A pin reads like a number but is no setting: refused, nothing sent.
    let ran = marc.run(&["settings", "set", "smoothie:alpha_step_pin=3", "--yes"]);
    assert_eq!(ran.code, 1, "{ran:?}");
    assert!(ran.out.contains("refused"), "{}", ran.out);
}

#[test]
fn s10b_c02_import_and_diff_take_a_config_and_change_only_the_keys_it_shares() {
    let (_connector, mut marc, board) = rig();
    let wanted = marc.home.path().join("wanted.txt");
    std::fs::write(
        &wanted,
        "acceleration 2800\nunknown_key 5\nalpha_step_pin 9.9\n",
    )
    .unwrap();
    let path = wanted.to_str().unwrap();
    let shown = marc.ok(&["settings", "diff", "-f", path]);
    assert!(
        shown.contains("smoothie:acceleration: 3000 -> 2800"),
        "{shown}"
    );
    assert!(
        shown.contains("smoothie:alpha_step_pin: not changed"),
        "{shown}"
    );
    assert_eq!(board.lock().unwrap().0, CONFIG, "diff writes nothing");
}

/// A value outside the catalogue's range that the board's config already holds fails no write
/// that keeps it: `export` then `import` of the same text, and `set` of the same value, exit 0
/// and send no `config-set`.
#[test]
fn s10b_c02_an_unchanged_row_outside_the_range_is_never_checked() {
    let (connector, mut marc, board) = rig_with(OUT_OF_RANGE);
    let copy = marc.home.path().join("copy");
    let path = copy.to_str().unwrap();
    marc.ok(&["settings", "export", "-f", path]);
    marc.ok(&["settings", "import", "-f", path, "--yes"]);
    marc.ok(&["settings", "set", "smoothie:alpha_steps_per_mm=0", "--yes"]);
    let board = board.lock().unwrap();
    assert_eq!(board.0, OUT_OF_RANGE);
    assert!(
        !board.1.iter().any(|l| l.starts_with("config-set")),
        "{:?}",
        board.1
    );
    assert!(!curvyo_connector_io::machine_dir::path_of(connector.dir.path(), "backups").exists());
}
