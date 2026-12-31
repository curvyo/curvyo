//! The virtual Duet against S3j-C10 to C13: each request and answer by bytes, the status
//! sequence of a job, `M0` only after `paused`, the logged moves equal the job's moves.

use super::*;
use crate::gcode_line::strip;
use crate::virtual_grbl::{Action, Modal, arc_segments, parse_line};
use std::fmt::Write as _;

const TWO_PARTS: &str = include_str!("../../tests/fixtures/duet_jobs/cnc_duet_two_parts.g");
const TOOL_CHANGE: &str = include_str!("../../tests/fixtures/duet_jobs/cnc_duet_tool_change.g");
const FILE: &str = "0:/gcodes/curvyo-job.g";

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// One request in, the response out: `(status line, headers, body)`.
fn call(
    d: &mut VirtualDuet,
    head: &str,
    key: Option<&str>,
    body: &[u8],
) -> (String, String, String) {
    let mut req = format!("{head} HTTP/1.1\r\nHost: duet\r\n");
    if let Some(k) = key {
        let _ = write!(req, "X-Session-Key: {k}\r\n");
    }
    if !body.is_empty() || head.starts_with("POST") {
        let _ = write!(req, "Content-Length: {}\r\n", body.len());
    }
    req += "\r\n";
    d.receive(req.as_bytes());
    d.receive(body);
    let out = text(&d.take_output());
    let (h, b) = out.split_once("\r\n\r\n").expect("a response");
    let (status, headers) = h.split_once("\r\n").unwrap_or((h, ""));
    (status.to_owned(), headers.to_owned(), b.to_owned())
}

fn connect(d: &mut VirtualDuet) -> String {
    let (status, _, body) = call(d, "GET /rr_connect?password=reprap", None, b"");
    assert_eq!(status, "HTTP/1.1 200 OK");
    let v: serde_json::Value = serde_json::from_str(&body).expect("json");
    assert_eq!(v["err"], 0);
    v["sessionKey"].to_string()
}

fn get(d: &mut VirtualDuet, key: &str, path: &str) -> String {
    call(d, &format!("GET /{path}"), Some(key), b"").2
}

fn status(d: &mut VirtualDuet, key: &str) -> String {
    let body = get(d, key, "rr_model?key=state.status&flags=d99v");
    serde_json::from_str::<serde_json::Value>(&body).expect("json")["result"]
        .as_str()
        .expect("word")
        .to_owned()
}

fn gcode(d: &mut VirtualDuet, key: &str, line: &str) -> String {
    get(d, key, &format!("rr_gcode?gcode={}", encode(line)))
}

fn upload(d: &mut VirtualDuet, key: &str, name: &str, bytes: &[u8]) -> String {
    call(
        d,
        &format!(
            "POST /rr_upload?name={}&time=2026-12-27T10:00:00",
            encode(name)
        ),
        Some(key),
        bytes,
    )
    .2
}

/// Uploads `job` and starts it.
fn start(d: &mut VirtualDuet, key: &str, job: &str) {
    assert_eq!(upload(d, key, FILE, job.as_bytes()), r#"{"err":0}"#);
    gcode(d, key, &format!("M32 \"{FILE}\""));
}

/// Lets time pass until `done` or the clock runs out.
fn run_until(d: &mut VirtualDuet, key: &str, want: &str) {
    for _ in 0..200_000 {
        d.advance(0.25);
        if status(d, key) == want {
            return;
        }
    }
    panic!("never reached {want}, status {}", status(d, key));
}

fn expected_points(job: &str) -> Vec<[f64; 3]> {
    let mut modal = Modal::default();
    let mut at = [0.0; 3];
    let mut points = Vec::new();
    for line in job.lines().map(strip).filter(|l| !l.is_empty()) {
        if line == "M453" || line == "M226" || line.starts_with("G4") {
            continue;
        }
        let actions = parse_line(&line.to_ascii_uppercase(), &mut modal, at).expect("parses");
        for action in actions {
            let chain = match action {
                Action::Move { target, .. } => vec![target],
                Action::Arc {
                    target,
                    offset,
                    radius,
                    clockwise,
                    ..
                } => arc_segments(at, target, offset, radius, clockwise, 0.002),
                _ => continue,
            };
            for p in chain {
                if (0..3)
                    .map(|i| (p[i] - at[i]) * (p[i] - at[i]))
                    .sum::<f64>()
                    .sqrt()
                    >= 1e-3
                {
                    points.push(p);
                }
                at = p;
            }
        }
    }
    points
}

#[test]
fn s3j_c10_connect_answers_a_session_key_and_the_err_words() {
    let mut d = VirtualDuet::new(true);
    let (status, headers, body) = call(&mut d, "GET /rr_connect?password=reprap", None, b"");
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(headers.contains("Content-Length: ") && headers.contains("Connection: keep-alive"));
    let v: serde_json::Value = serde_json::from_str(&body).expect("json");
    assert!(
        v["err"] == 0 && v["sessionKey"].is_u64() && v["sessionTimeout"] == 8000,
        "{body}"
    );
    d.require_password("secret");
    assert_eq!(
        call(&mut d, "GET /rr_connect?password=reprap", None, b"").2,
        r#"{"err":1}"#
    );
    d.fill_sessions();
    assert_eq!(
        call(&mut d, "GET /rr_connect?password=secret", None, b"").2,
        r#"{"err":2}"#
    );
}

#[test]
fn s3j_c10_without_a_session_every_request_is_401_and_the_key_must_match() {
    let mut d = VirtualDuet::new(true);
    let (s, _, _) = call(&mut d, "GET /rr_model?key=state.status", None, b"");
    assert_eq!(s, "HTTP/1.1 401 Unauthorized");
    let key = connect(&mut d);
    assert_eq!(status(&mut d, &key), "idle");
    assert_eq!(
        call(&mut d, "GET /rr_model?key=state.status", Some("0"), b"").0,
        "HTTP/1.1 401 Unauthorized"
    );
    d.expire_session();
    assert_eq!(
        call(&mut d, "GET /rr_reply", Some(&key), b"").0,
        "HTTP/1.1 401 Unauthorized"
    );
    let again = connect(&mut d);
    assert_ne!(again, key, "a new session has a new key");
    assert_eq!(
        call(&mut d, "GET /rr_reply", Some(&again), b"").0,
        "HTTP/1.1 200 OK"
    );
}

#[test]
fn s3j_c10_older_firmware_has_no_session_key() {
    let mut d = VirtualDuet::new(true);
    d.without_session_key();
    let (_, _, body) = call(&mut d, "GET /rr_connect?password=reprap", None, b"");
    assert!(!body.contains("sessionKey"), "{body}");
    assert_eq!(
        call(&mut d, "GET /rr_reply", None, b"").0,
        "HTTP/1.1 200 OK"
    );
}

#[test]
fn s3j_c11_upload_then_download_returns_the_bytes_and_a_missing_file_is_404() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    assert_eq!(
        upload(&mut d, &key, FILE, b"G0 X1\nG0 X2\n"),
        r#"{"err":0}"#
    );
    assert_eq!(d.file(FILE), Some(&b"G0 X1\nG0 X2\n"[..]));
    let (s, _, body) = call(
        &mut d,
        &format!("GET /rr_download?name={}", encode(FILE)),
        Some(&key),
        b"",
    );
    assert_eq!(
        (s.as_str(), body.as_str()),
        ("HTTP/1.1 200 OK", "G0 X1\nG0 X2\n")
    );
    let (s, _, _) = call(
        &mut d,
        "GET /rr_download?name=0%3A%2Fgcodes%2Fnone.g",
        Some(&key),
        b"",
    );
    assert_eq!(s, "HTTP/1.1 404 Not Found");
}

#[test]
fn s3j_c11_a_body_split_over_two_writes_is_served_once_and_a_refused_upload_stores_nothing() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    let req = format!(
        "POST /rr_upload?name={} HTTP/1.1\r\nX-Session-Key: {key}\r\nContent-Length: 6\r\n\r\nG0 ",
        encode(FILE)
    );
    d.receive(req.as_bytes());
    assert!(
        d.take_output().is_empty(),
        "no answer before the body is whole"
    );
    d.receive(b"X1\n");
    assert!(text(&d.take_output()).ends_with(r#"{"err":0}"#));
    let mut r = VirtualDuet::new(true);
    let key = connect(&mut r);
    r.refuse_uploads();
    assert_eq!(upload(&mut r, &key, FILE, b"x"), r#"{"err":1}"#);
    assert!(r.file(FILE).is_none());
}

#[test]
fn s3j_c11_a_readback_that_differs_is_scriptable() {
    let mut d = VirtualDuet::new(true);
    d.corrupt_readback();
    let key = connect(&mut d);
    upload(&mut d, &key, FILE, b"G0 X1\n");
    let body = get(&mut d, &key, &format!("rr_download?name={}", encode(FILE)));
    assert_ne!(body, "G0 X1\n");
}

#[test]
fn s3j_c12_the_model_keys_status_job_and_axes() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    let job: serde_json::Value =
        serde_json::from_str(&get(&mut d, &key, "rr_model?key=job&flags=d99v")).expect("json");
    assert_eq!(job["result"]["filePosition"], 0);
    assert_eq!(job["result"]["lastFileAborted"], false);
    assert!(job["result"].get("lastFileName").is_none());
    let axes: serde_json::Value =
        serde_json::from_str(&get(&mut d, &key, "rr_model?key=move.axes&flags=d99v"))
            .expect("json");
    let z = &axes["result"][2];
    assert_eq!(
        (
            z["letter"].as_str(),
            z["homed"].as_bool(),
            z["max"].as_f64()
        ),
        (Some("Z"), Some(true), Some(60.0))
    );
    let mut u = VirtualDuet::new(true);
    u.set_unhomed();
    let key = connect(&mut u);
    assert!(get(&mut u, &key, "rr_model?key=move.axes").contains(r#""homed":false"#));
    assert!(get(&mut u, &key, "rr_model?key=nothing").contains(r#""result":null"#));
}

#[test]
fn s3j_c12_the_status_sequence_of_a_job_and_its_end_words() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    start(&mut d, &key, TWO_PARTS);
    assert_eq!(status(&mut d, &key), "processing");
    d.advance(2.0);
    assert_eq!(status(&mut d, &key), "processing");
    let job: serde_json::Value =
        serde_json::from_str(&get(&mut d, &key, "rr_model?key=job")).expect("json");
    let pos = job["result"]["filePosition"].as_u64().expect("position");
    assert!(pos > 0 && pos <= TWO_PARTS.len() as u64);
    run_until(&mut d, &key, "idle");
    let job: serde_json::Value =
        serde_json::from_str(&get(&mut d, &key, "rr_model?key=job")).expect("json");
    assert_eq!(job["result"]["lastFileName"], FILE);
    assert_eq!(job["result"]["lastFileAborted"], false);
    assert_eq!(job["result"]["lastFileCancelled"], false);
    assert_eq!(get(&mut d, &key, "rr_reply"), "");
}

#[test]
fn s3j_c12_the_moves_it_ran_equal_the_jobs_moves_in_order() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    start(&mut d, &key, TWO_PARTS);
    run_until(&mut d, &key, "idle");
    let ran: Vec<[f64; 3]> = d.executed().iter().map(|e| e.target).collect();
    let want = expected_points(TWO_PARTS);
    assert!(want.len() > 10);
    assert_eq!(ran.len(), want.len());
    for (got, want) in ran.iter().zip(&want) {
        assert!(
            (0..3).all(|i| (got[i] - want[i]).abs() < 1e-9),
            "{got:?} {want:?}"
        );
    }
    assert!(d.executed().windows(2).all(|w| w[0].at <= w[1].at));
    assert!(d.executed().iter().any(|e| e.spindle_on));
}

#[test]
fn s3j_c12_m25_pauses_after_the_queue_m24_resumes_and_m0_takes_a_paused_board() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    start(&mut d, &key, TWO_PARTS);
    d.advance(1.0);
    gcode(&mut d, &key, "M25");
    assert_eq!(status(&mut d, &key), "pausing");
    run_until(&mut d, &key, "paused");
    let at = d.executed().len();
    d.advance(5.0);
    assert_eq!(d.executed().len(), at, "nothing runs while paused");
    gcode(&mut d, &key, "M24");
    assert_eq!(status(&mut d, &key), "processing");
    d.advance(1.0);
    gcode(&mut d, &key, "M25");
    run_until(&mut d, &key, "paused");
    gcode(&mut d, &key, "M0");
    assert_eq!(status(&mut d, &key), "cancelling");
    d.advance(0.0);
    assert_eq!(status(&mut d, &key), "idle");
    let job = get(&mut d, &key, "rr_model?key=job");
    assert!(
        job.contains(r#""lastFileCancelled":true"#) && job.contains(FILE),
        "{job}"
    );
    let log: Vec<_> = d
        .gcodes
        .iter()
        .map(|(s, l)| (s.word(), l.as_str()))
        .collect();
    assert!(
        log.contains(&("paused", "M0")),
        "M0 arrives at a paused board: {log:?}"
    );
    assert_ne!(d.executed().len(), 0);
}

#[test]
fn s3j_c12_an_m226_line_pauses_the_file_after_the_moves_before_it() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    start(&mut d, &key, TOOL_CHANGE);
    run_until(&mut d, &key, "paused");
    let job: serde_json::Value =
        serde_json::from_str(&get(&mut d, &key, "rr_model?key=job")).expect("json");
    let pos =
        usize::try_from(job["result"]["filePosition"].as_u64().expect("position")).expect("fits");
    let at = TOOL_CHANGE.find("M226").expect("M226");
    assert!(
        TOOL_CHANGE[..pos].ends_with("M226\n"),
        "{}",
        &TOOL_CHANGE[at..pos]
    );
    let before = d.executed().len();
    assert!(before > 0);
    gcode(&mut d, &key, "M24");
    run_until(&mut d, &key, "idle");
    assert!(d.executed().len() > before);
    let ran: Vec<[f64; 3]> = d.executed().iter().map(|e| e.target).collect();
    assert_eq!(ran.len(), expected_points(TOOL_CHANGE).len());
}

#[test]
fn s3j_c12_an_error_line_is_an_error_reply_and_the_file_goes_on() {
    let mut d = VirtualDuet::new(true);
    d.script_error_at_line(10);
    let key = connect(&mut d);
    start(&mut d, &key, TWO_PARTS);
    d.advance(1.0);
    let reply = get(&mut d, &key, "rr_reply");
    assert!(reply.starts_with("Error: "), "{reply}");
    run_until(&mut d, &key, "idle");
    // The refused `G1 Z-1` is not run; the other moves are (a following move may fall away
    // with it, as it ends where the head already stands).
    let all = expected_points(TWO_PARTS).len();
    assert!(
        d.executed().len() < all && d.executed().len() + 3 >= all,
        "{}",
        d.executed().len()
    );
}

#[test]
fn s3j_c12_a_reply_not_fetched_within_a_second_is_dropped() {
    let mut d = VirtualDuet::new(true);
    d.script_error_at_line(1);
    let key = connect(&mut d);
    start(&mut d, &key, "G0 X1\n");
    d.advance(0.5);
    assert!(get(&mut d, &key, "rr_reply").starts_with("Error"));
    let mut d = VirtualDuet::new(true);
    d.script_error_at_line(1);
    let key = connect(&mut d);
    start(&mut d, &key, "G0 X1\n");
    d.advance(0.5);
    d.advance(1.1);
    assert_eq!(get(&mut d, &key, "rr_reply"), "");
}

#[test]
fn s3j_c12_m112_halts_until_m999_and_the_file_is_aborted() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    start(&mut d, &key, TWO_PARTS);
    d.advance(1.0);
    gcode(&mut d, &key, "M112");
    assert_eq!(status(&mut d, &key), "halted");
    d.advance(5.0);
    assert_eq!(status(&mut d, &key), "halted");
    let job = get(&mut d, &key, "rr_model?key=job");
    assert!(job.contains(r#""lastFileAborted":true"#), "{job}");
    gcode(&mut d, &key, "M999");
    assert_eq!(status(&mut d, &key), "idle");
}

#[test]
fn s3j_c12_m32_needs_an_idle_board_and_a_file() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    gcode(&mut d, &key, "M32 \"0:/gcodes/none.g\"");
    assert!(get(&mut d, &key, "rr_reply").starts_with("Error: M32"));
    assert_eq!(status(&mut d, &key), "idle");
    start(&mut d, &key, TWO_PARTS);
    gcode(&mut d, &key, &format!("M32 \"{FILE}\""));
    assert!(get(&mut d, &key, "rr_reply").contains("already running"));
}

#[test]
fn s3j_c10_close_mode_ends_the_connection_after_each_response_and_accept_reopens() {
    let mut d = VirtualDuet::new(false);
    let (_, headers, _) = call(&mut d, "GET /rr_connect?password=reprap", None, b"");
    assert!(headers.contains("Connection: close"));
    assert!(d.closed());
    d.receive(b"GET /rr_reply HTTP/1.1\r\n\r\n");
    assert!(
        d.take_output().is_empty(),
        "a closed connection answers nothing"
    );
    d.accept();
    assert!(!d.closed());
    let (s, _, _) = call(&mut d, "GET /rr_reply", Some("1000002"), b"");
    assert_eq!(s, "HTTP/1.1 200 OK", "the session survives the connection");
}

#[test]
fn s3j_c10_keep_alive_serves_two_requests_in_one_write_in_order() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    let one = format!("GET /rr_model?key=state.status HTTP/1.1\r\nX-Session-Key: {key}\r\n\r\n");
    d.receive(format!("{one}{one}").as_bytes());
    let out = text(&d.take_output());
    assert_eq!(out.matches("HTTP/1.1 200 OK").count(), 2);
    assert!(!d.closed());
    // A client that asks for it closes the connection even in keep-alive mode.
    d.receive(
        format!("GET /rr_reply HTTP/1.1\r\nX-Session-Key: {key}\r\nConnection: close\r\n\r\n")
            .as_bytes(),
    );
    assert!(d.closed());
}

#[test]
fn s3j_c10_a_chunked_request_and_an_unknown_path_are_refused() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    d.receive(b"POST /rr_upload?name=x HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n");
    assert!(text(&d.take_output()).starts_with("HTTP/1.1 400"));
    assert_eq!(
        call(&mut d, "GET /nothing", Some(&key), b"").0,
        "HTTP/1.1 404 Not Found"
    );
}

#[test]
fn s3j_c10_emergency_stop_with_no_job_is_taken_on_the_session() {
    let mut d = VirtualDuet::new(true);
    let key = connect(&mut d);
    assert_eq!(gcode(&mut d, &key, "M112"), r#"{"buff":240}"#);
    assert_eq!(status(&mut d, &key), "halted");
    assert_eq!(
        d.requests.last().map(String::as_str),
        Some("GET /rr_model?key=state.status&flags=d99v HTTP/1.1")
    );
}
