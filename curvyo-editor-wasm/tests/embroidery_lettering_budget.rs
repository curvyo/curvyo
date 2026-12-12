//! The budgets of `specs/0160-embroidery` criterion 169 (`adrs.md` EM57): typing one letter into a
//! text of 20 letters in Source Sans 3 at 10 mm regenerates its stitches and draws the frame within
//! 50 ms in a Satin column and within 25 ms in a Tatami, in thread CPU time, median of the runs;
//! the same text in the Ink/Stitch-format test font within 25 ms; and Add font's check of a large
//! generated Ink/Stitch font (about 21 MB of SVG, the size of the largest upstream font) within
//! 200 ms; and criterion 194, a 40-letter text in a Lettering. Asserted in release builds (`--release`), printed in debug.
#![allow(clippy::unwrap_used, missing_docs)]

mod cpu_time;

use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use curvyo_document_core::Point;
use curvyo_editor_wasm::{Session, Tool};
use curvyo_ui_core::{FontBlock, TextInput};

const TIMED: bool = !cfg!(debug_assertions);
const SANS: &str = "source-sans-3/SourceSans3-Regular.otf";
const STITCH_ID: &str = "curvyo_stitch_test.zip";
const STITCH: &[u8] =
    include_bytes!("../../curvyo-text-core/tests/fixtures/stitch_font/curvyo_stitch_test.zip");

fn check(name: &str, took: Duration, budget: Duration) {
    eprintln!("{name}: {took:?} (thread CPU, median, budget {budget:?})");
    if TIMED {
        assert!(took <= budget, "{name}: {took:?} > {budget:?}");
    }
}

fn load(s: &mut Session) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../frontend/public/fonts");
    for file in s.wanted_font_files() {
        let bytes = if file == STITCH_ID {
            STITCH.to_vec()
        } else {
            std::fs::read(dir.join(&file)).unwrap()
        };
        assert!(s.add_font_file(&file, &bytes));
    }
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

/// An embroidery page with a 20-letter text at 10 mm in an operation of `kind`, in edit mode.
fn editing(kind: &str) -> Session {
    editing_in(kind, "Embroideredlettering", false)
}

/// [`editing`] with `text`, in the Ink/Stitch test font when `stitch`.
fn editing_in(kind: &str, text: &str, stitch: bool) -> Session {
    let mut s = Session::new(169);
    s.resize_viewport(1600.0, 1000.0);
    s.set_font_list(
        FontBlock::Included,
        vec![(SANS.into(), "Source Sans 3".into(), "Regular".into(), 0)],
        Vec::new(),
    );
    if stitch {
        s.set_font_list_with_kinds(
            FontBlock::Curvyo,
            vec![(
                STITCH_ID.into(),
                "Curvyo Stitch Test".into(),
                "Regular".into(),
                0,
                curvyo_document_core::FontKind::Stitch,
            )],
            Vec::new(),
        );
    }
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
    for ch in text.chars() {
        s.text_input(TextInput::Insert(ch.to_string()));
    }
    load(&mut s);
    let _ = s.set_text_size(10.0);
    load(&mut s);
    let _ = s.escape();
    if stitch {
        s.pick_font_face(STITCH_ID, 0);
        load(&mut s);
        let d = curvyo_document_core::unpack(171, &s.pack("budget").unwrap()).unwrap();
        assert!(d.read_objects().objects.iter().any(|o| matches!(
            o,
            curvyo_document_core::ObjectSnapshot::Text(t)
                if t.font.kind == curvyo_document_core::FontKind::Stitch
        )));
    }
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
    typed_in(editing(kind), "e")
}

fn typed_in(mut s: Session, letter: &str) -> Duration {
    let _ = s.stitch_regenerations_for_tests();
    let mut times = Vec::new();
    for _ in 0..7 {
        let ((), took) = cpu_time::cpu_time_of(|| {
            s.text_input(TextInput::Insert(letter.into()));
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

#[test]
fn e169_one_letter_typed_into_an_inkstitch_font_text() {
    let s = editing_in("tatami_fill", "HILOHILOHILOHILOHILO", true);
    check(
        "0160 169: one letter typed, Ink/Stitch font",
        typed_in(s, "O"),
        Duration::from_millis(25),
    );
}

/// A generated Ink/Stitch font of about 21 MB of SVG: 300 glyph layers of 70 kB of path data.
fn large_font() -> Vec<u8> {
    let json = br#"{"name": "Large", "font_license": "SIL OFL 1.1", "leading": 100}"#.to_vec();
    let mut svg = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" width="100" height="100" viewBox="0 0 100 100">"#,
    );
    let mut d = String::from("M 0,0");
    for k in 0..5_000 {
        let _ = write!(d, " L {}.5,{}.25", k % 97, k % 89);
    }
    for k in 0..300_u32 {
        let c = char::from_u32(0x4E00 + k).unwrap();
        let _ = write!(
            svg,
            r#"<g inkscape:label="GlyphLayer-{c}" inkscape:groupmode="layer"><path style="fill:none;stroke:#000" d="{d}"/></g>"#
        );
    }
    svg.push_str("</svg>");
    let files = vec![
        ("font.json".to_owned(), json),
        ("ltr.svg".to_owned(), svg.into_bytes()),
        (
            "LICENSE".to_owned(),
            b"SIL Open Font License, Version 1.1".to_vec(),
        ),
    ];
    curvyo_editor_wasm::stitch_folder_zip("large", &files).unwrap()
}

#[test]
fn e169_adding_the_largest_inkstitch_font_is_an_index_scan() {
    let zip = large_font();
    let mut times = Vec::new();
    for _ in 0..3 {
        let (checked, took) = cpu_time::cpu_time_of(|| curvyo_editor_wasm::stitch_font_check(&zip));
        assert!(checked.contains("\"stitch\":true"), "{checked}");
        times.push(took);
    }
    check(
        "0160 169: Add font of a 21 MB Ink/Stitch font",
        median(times),
        Duration::from_millis(200),
    );
}

/// `specs/0160-embroidery` criterion 194 (`adrs.md` EM75): a 40-letter text in the Ink/Stitch
/// test font in a Lettering rebuilt with its frame within 150 ms after one letter is typed; the
/// same in Source Sans 3 (EM74's two offsets per glyph) is printed for the architect, not
/// asserted (the probe EM75 asks for).
#[test]
fn e194_a_forty_letter_text_in_a_lettering() {
    let forty = "HILOHILOHILOHILOHILOHILOHILOHILOHILOHILO";
    check(
        "e194 40 letters in the stitch font in a Lettering",
        typed_in(editing_in("lettering", forty, true), "O"),
        Duration::from_millis(150),
    );
    let outline = typed_in(editing_in("lettering", forty, false), "O");
    eprintln!("e194 probe: 40 letters of Source Sans 3 in a Lettering: {outline:?} (thread CPU)");
}
