//! Budget of ADR 0108 decision 10: building or reading a payload of 8 KiB takes at most 1 ms of
//! thread CPU time (asserted in a release build, printed in a debug build, as the other budget
//! tests do).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::Duration;

use curvyo_codes_core::content::{Contact, Content, ContentType, build, import, read, read_exact};

/// The CPU time the calling thread has used so far (`/proc/thread-self/schedstat`, as the
/// library budget of `curvyo-ui-core`), wall time where the file does not exist.
fn thread_cpu() -> Duration {
    std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .map_or_else(
            || {
                static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
                START.get_or_init(std::time::Instant::now).elapsed()
            },
            Duration::from_nanos,
        )
}

/// The calls per measurement: the thread's CPU clock ticks coarsely, so one call reads 0 and the
/// mean of many is the figure.
const CALLS: u32 = 500;

fn check(label: &str, total: Duration) {
    let each = total / CALLS;
    let budget = Duration::from_millis(1);
    println!("{label}: {each:?} each over {CALLS} calls (budget {budget:?})");
    if !cfg!(debug_assertions) && std::path::Path::new("/proc/thread-self/schedstat").exists() {
        assert!(each <= budget, "{label}: {each:?} is over {budget:?}");
    }
}

#[test]
fn building_and_reading_8_kib_takes_at_most_1_ms_of_cpu_time() {
    let body = "line of text with \u{fc}mlauts \u{1f44b}\n".repeat(8192 / 28);
    let email = Content::Email {
        to: "a@example.org, b@example.org".into(),
        cc: String::new(),
        bcc: String::new(),
        subject: "Subject".into(),
        body,
    };
    let url = Content::Url {
        address: format!("https://example.com/{}", "a b/".repeat(2000)),
    };
    // Slice 2: a card with an 8 KiB note (folded about every 75 octets) is built and read too.
    let mut card = Contact::empty();
    "Maria".clone_into(&mut card.given);
    card.note = "line of text with \u{fc}mlauts \u{1f44b}\n".repeat(8192 / 28);
    let card = Content::Contact(Box::new(card));
    for (name, content) in [("email", email), ("url", url), ("card", card)] {
        let payload = build(&content).unwrap();
        assert!(payload.text.len() >= 8000, "{name}: {}", payload.text.len());
        let start = thread_cpu();
        for _ in 0..CALLS {
            std::hint::black_box(build(std::hint::black_box(&content)).unwrap());
        }
        check(
            &format!("build {name} ({} bytes)", payload.text.len()),
            thread_cpu().saturating_sub(start),
        );
        let start = thread_cpu();
        for _ in 0..CALLS {
            std::hint::black_box(read_exact(
                content.content_type(),
                std::hint::black_box(&payload.text),
            ));
        }
        check(&format!("read {name}"), thread_cpu().saturating_sub(start));
        assert!(read(ContentType::Text, &payload.text).is_some());
        if name == "card" {
            let start = thread_cpu();
            for _ in 0..CALLS {
                std::hint::black_box(import(std::hint::black_box(&payload.text)));
            }
            check("import card", thread_cpu().saturating_sub(start));
        }
    }
}
