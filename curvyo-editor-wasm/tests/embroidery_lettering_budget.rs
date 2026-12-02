//! The budgets of `specs/0160-embroidery` criterion 169 (`adrs.md` EM57): typing one letter into a
//! text of 20 letters in Source Sans 3 at 10 mm regenerates its stitches and draws the frame within
//! 50 ms in a Satin column and within 25 ms in a Tatami, in thread CPU time, median of the runs.
//! Asserted in release builds (`--release`), printed in debug.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::path::PathBuf;
use std::time::Duration;

use curvyo_document_core::Point;
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::{FontBlock, TextInput};

const TIMED: bool = !cfg!(debug_assertions);
const SANS: &str = "source-sans-3/SourceSans3-Regular.otf";

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, median, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn load(s: &mut Session) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts");
    for file in s.wanted_font_files() {
        assert!(s.add_font_file(&file, &std::fs::read(dir.join(&file)).unwrap()));
    }
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

/// An embroidery page with a 20-letter text at 10 mm in an operation of `kind`, in edit mode.
fn editing(kind: &str) -> Session {
    let mut s = Session::new(169);
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list(
        FontBlock::Included,
        vec![(SANS.into(), "Source Sans 3".into(), "Regular".into(), 0)],
        Vec::new(),
    );
    load(&mut s);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    let d = curvyo_document_core::unpack(170, &s.pack("budget").unwrap()).unwrap();
    let page = d
        .manufacturings()
        .into_iter()
        .find(|m| m.process == "curvyo.embroidery")
        .and_then(|m| m.page)
        .unwrap();
    let c = Point::new(
        page.origin.x + page.size.width.as_mm() / 2.0,
        page.origin.y + page.size.height.as_mm() / 2.0,
    );
    let at = Point::new(c.x - 60.0, c.y);
    s.set_tool(Tool::Text);
    click(&mut s, at);
    for ch in "Embroideredlettering".chars() {
        s.text_input(TextInput::Insert(ch.to_string()));
    }
    load(&mut s);
    let _ = s.set_text_size(10.0);
    load(&mut s);
    let _ = s.escape();
    let _ = s.escape();
    assert!(s.press_operation_kind(kind, false).is_some());
    let _ = s.frame_draw_list();
    s.set_tool(Tool::Text);
    click(&mut s, Point::new(at.x + 2.0, at.y - 3.0));
    assert!(s.text_editing());
    let _ = s.frame_draw_list();
    s
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn typed(kind: &str) -> Duration {
    let mut s = editing(kind);
    let _ = s.stitch_regenerations_for_tests();
    let mut times = Vec::new();
    for _ in 0..7 {
        let ((), took) = cpu_time::cpu_time_of(|| {
            s.text_input(TextInput::Insert("e".into()));
            let _ = s.frame_draw_list();
        });
        times.push(took);
    }
    assert!(
        s.stitch_regenerations_for_tests() >= 7,
        "each letter regenerates"
    );
    median(times)
}

#[test]
fn e169_one_letter_typed_into_a_satin_column_text() {
    check(
        "0160 169: one letter typed, Satin column",
        typed("satin_column"),
        Duration::from_millis(50),
    );
}

#[test]
fn e169_one_letter_typed_into_a_tatami_text() {
    check(
        "0160 169: one letter typed, Tatami",
        typed("tatami_fill"),
        Duration::from_millis(25),
    );
}
