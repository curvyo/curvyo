//! The thread link on a paint (`specs/0022-color-management` R9, criteria 77 to 82, ADR 92ty).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use std::path::PathBuf;

use curvyo_document_core::{Color, Point};
use curvyo_editor_wasm::{ColourSide, KeyInput, Session, SvgExportResult, Tool};
use curvyo_extension_core::{Extension, Manifest, ProvidedEntry, ProvidedPalette};
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::{StyleField, SvgExportOptions};

const CHART: &str = "test.charts/threads";

static ENTRIES: [ProvidedEntry; 3] = [
    ProvidedEntry {
        rgba: [200, 10, 20, 255],
        name: Some("Red"),
        code: Some("1147"),
    },
    ProvidedEntry {
        rgba: [10, 120, 30, 255],
        name: None,
        code: Some("1250"),
    },
    ProvidedEntry {
        rgba: [1, 2, 3, 255],
        name: Some("No code"),
        code: None,
    },
];
static PALETTES: [ProvidedPalette; 1] = [ProvidedPalette {
    id: "threads",
    name: "Threads",
    maker: Some("Acme"),
    entries: &ENTRIES,
}];
struct Charts;
impl Extension for Charts {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "test.charts",
            name: "Charts",
            version: "0",
            licence: "MIT",
            contributions: Vec::new(),
        }
    }
    fn palettes(&self) -> &'static [ProvidedPalette] {
        &PALETTES
    }
}
static CHARTS: Charts = Charts;
static PROVIDERS: [&dyn Extension; 1] = [&CHARTS];

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn key(s: &mut Session, k: &str, ctrl: bool) {
    s.key_down(KeyInput {
        key: k,
        ctrl,
        ..KeyInput::default()
    });
}

/// One selected square.
fn ready() -> Session {
    let mut s = Session::new(1);
    s.set_palette_providers(&PROVIDERS);
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(0.0, 0.0), false);
    s.pointer_up(pt(20.0, 20.0), false, false);
    s.set_tool(Tool::Select);
    s.escape();
    s.pointer_hover(pt(-15.0, -30.0), false, false);
    s.pointer_down(pt(-15.0, -30.0), false);
    s.pointer_hover(pt(35.0, 30.0), false, false);
    s.pointer_up(pt(35.0, 30.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
    s.set_fill_paint(true);
    s.colour_history_saved();
    s.load_colour_history(None);
    s
}

fn threads(s: &Session) -> Vec<(String, String, usize)> {
    s.thread_uses(false)
        .threads
        .into_iter()
        .map(|t| (t.maker, t.code, t.objects))
        .collect()
}

fn red() -> (String, String, usize) {
    ("Acme".into(), "1147".into(), 1)
}

#[test]
fn applying_an_entry_writes_colour_and_link_in_one_step_and_undo_takes_both() {
    let mut s = ready();
    let steps = s.history_len();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    assert_eq!(s.history_len(), steps + 1, "one undo step");
    assert_eq!(threads(&s), [red()]);
    let uses = s.thread_uses(false);
    assert_eq!(uses.threads[0].name.as_deref(), Some("Red"));
    // The stroke is a plain black: a colour without a thread.
    assert_eq!(uses.colours.len(), 1);
    s.undo();
    assert_eq!(threads(&s), Vec::new());
    s.redo();
    assert_eq!(threads(&s), [red()], "redo takes the link with the colour");
}

#[test]
fn the_link_is_per_paint_and_an_entry_without_a_code_writes_none() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    assert!(s.apply_palette_entry(ColourSide::Stroke, CHART, 1));
    let mut held = threads(&s);
    held.sort();
    assert_eq!(
        held,
        [red(), ("Acme".into(), "1250".into(), 1)],
        "fill and stroke hold different threads"
    );
    assert!(s.apply_palette_entry(ColourSide::Stroke, CHART, 2));
    assert_eq!(
        threads(&s),
        [red()],
        "an entry without a code drops the stroke link"
    );
}

#[test]
fn edits_that_leave_the_rgb_keep_the_link_and_every_other_route_drops_it() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    // Move, opacity and width leave the colour alone.
    key(&mut s, "ArrowRight", false);
    assert_eq!(s.set_style_text(StyleField::FillOpacity, "50"), Ok(true));
    assert_eq!(s.set_style_text(StyleField::StrokeWidth, "2"), Ok(true));
    assert_eq!(threads(&s), [red()]);
    // Another colour by the hex field drops it, and the old colour's link does not return.
    assert_eq!(s.set_style_text(StyleField::FillColor, "#336699"), Ok(true));
    assert_eq!(threads(&s), Vec::new());
    s.undo();
    assert_eq!(
        threads(&s),
        [red()],
        "undo restores the colour with its link"
    );
    // History and the eyedropper's route are colour commits too.
    assert!(s.apply_colour_swatch(ColourSide::Fill, Swatch::from_hex("#336699FF").unwrap()));
    assert_eq!(threads(&s), Vec::new());
}

#[test]
fn the_old_button_restores_the_colour_with_its_link() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    // Take the colour as "old" by deselecting and selecting again, then change it.
    s.escape();
    s.refresh_colour_old();
    s.pointer_hover(pt(-15.0, -30.0), false, false);
    s.pointer_down(pt(-15.0, -30.0), false);
    s.pointer_hover(pt(35.0, 30.0), false, false);
    s.pointer_up(pt(35.0, 30.0), false, false);
    s.refresh_colour_old();
    assert!(s.apply_colour_swatch(ColourSide::Fill, Swatch::from_hex("#336699FF").unwrap()));
    assert_eq!(threads(&s), Vec::new());
    assert!(s.restore_old_colours(ColourSide::Fill));
    assert_eq!(threads(&s), [red()]);
}

#[test]
fn duplicate_copy_paste_and_a_clone_carry_the_link() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    key(&mut s, "d", true);
    assert_eq!(
        threads(&s),
        [("Acme".into(), "1147".into(), 2)],
        "duplicate"
    );
    key(&mut s, "c", true);
    key(&mut s, "v", true);
    assert!(s.paste_held());
    assert_eq!(threads(&s)[0].2, 3, "copy and paste");
    let before = s.thread_uses(false).threads[0].objects;
    assert!(s.linked_clone_shown());
    let _ = s.linked_clone();
    assert!(
        s.thread_uses(false).threads[0].objects > before,
        "a clone reads its original's link"
    );
}

#[test]
fn a_link_whose_rgb_differs_is_not_in_effect_and_a_job_lists_threads_and_bare_colours() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 1));
    let uses = s.thread_uses(true);
    assert_eq!(uses.threads.len(), 1);
    assert_eq!(
        uses.colours,
        [curvyo_document_core::ColourUse {
            rgb: Color { r: 0, g: 0, b: 0 },
            objects: 1
        }],
        "the black stroke has no thread"
    );
}

fn export(s: &Session) -> String {
    match s.export_svg(SvgExportOptions::default()) {
        SvgExportResult::Written { text, .. } => text,
        _ => panic!("the export failed"),
    }
}

#[test]
fn the_link_survives_a_curvyo_svg_round_trip_and_a_plain_reader_sees_the_colour_only() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    assert!(s.apply_palette_entry(ColourSide::Stroke, CHART, 1));
    s.set_fill_paint(true);
    let svg = export(&s);
    assert!(
        svg.contains(
            "curvyo:fill-thread=\"maker=Acme;code=1147;name=Red;palette=test.charts/threads\""
        ),
        "{svg}"
    );
    assert!(
        svg.contains("curvyo:stroke-thread=\"maker=Acme;code=1250;palette=test.charts/threads\"")
    );
    // The colours are in the standard attributes, so a plain reader keeps them.
    assert!(svg.to_lowercase().contains("c80a14"), "{svg}");

    let mut other = Session::new(2);
    other
        .import_svg(svg.as_bytes(), "threads.svg")
        .expect("the file is read");
    let mut held = other
        .thread_uses(false)
        .threads
        .into_iter()
        .map(|t| (t.maker, t.code, t.name))
        .collect::<Vec<_>>();
    held.sort();
    assert_eq!(
        held,
        [
            ("Acme".into(), "1147".into(), Some("Red".into())),
            ("Acme".into(), "1250".into(), None)
        ]
    );

    // Without the profile marker the attributes are ignored: the colour is all that is left.
    let plain = svg
        .replace("curvyo:format=\"1\"", "")
        .replace("curvyo:fill-thread", "data-x")
        .replace("curvyo:stroke-thread", "data-y");
    let mut third = Session::new(3);
    third
        .import_svg(plain.as_bytes(), "plain.svg")
        .expect("read");
    assert_eq!(third.thread_uses(false).threads.len(), 0);
}

#[test]
fn a_link_whose_palette_is_gone_keeps_its_maker_code_and_name() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    s.set_palette_providers(&[]);
    let uses = s.thread_uses(false);
    assert_eq!(uses.threads[0].code, "1147");
    assert_eq!(uses.threads[0].name.as_deref(), Some("Red"));
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/thread_link_v109.curvyo")
}

/// `CURVYO_WRITE_FIXTURES=1` rewrites `thread_link_v109.curvyo`: one square whose fill and stroke
/// carry a link, saved at format 109.
#[test]
fn the_v109_golden_keeps_its_links_and_a_stale_one_is_not_in_effect() {
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        let mut s = ready();
        assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
        assert!(s.apply_palette_entry(ColourSide::Stroke, CHART, 1));
        s.set_fill_paint(true);
        std::fs::write(fixture(), s.pack_for_save().unwrap()).unwrap();
    }
    let bytes = std::fs::read(fixture()).unwrap();
    let mut s = Session::open(7, &bytes).unwrap();
    let mut held = threads(&s);
    held.sort();
    assert_eq!(held, [red(), ("Acme".into(), "1250".into(), 1)]);
    // A colour set by another route leaves the stored link out of effect, and the link is dropped.
    s.set_tool(Tool::Select);
    key(&mut s, "a", true);
    assert_eq!(s.set_style_text(StyleField::FillColor, "#123456"), Ok(true));
    assert_eq!(threads(&s), [("Acme".into(), "1250".into(), 1)]);
}

#[test]
fn a_paint_that_is_off_is_not_counted_as_a_thread_or_a_colour() {
    let mut s = ready();
    assert!(s.apply_palette_entry(ColourSide::Stroke, CHART, 0));
    s.set_stroke_paint(false);
    s.set_fill_paint(false);
    let uses = s.thread_uses(false);
    assert_eq!(uses.threads.len(), 0);
    assert_eq!(uses.colours.len(), 0);
}

fn side(s: &mut Session, name: &str) -> serde_json::Value {
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    view[name].clone()
}

#[test]
fn the_colour_view_names_the_thread_and_says_when_threads_differ() {
    let mut s = ready();
    assert_eq!(side(&mut s, "fill")["thread"], serde_json::Value::Null);
    assert!(s.apply_palette_entry(ColourSide::Fill, CHART, 0));
    let fill = side(&mut s, "fill");
    assert_eq!(fill["thread"]["maker"], "Acme");
    assert_eq!(fill["thread"]["code"], "1147");
    assert_eq!(fill["thread"]["name"], "Red");
    assert_eq!(fill["thread"]["rgb"], "#C80A14");
    assert_eq!(fill["threadsDiffer"], false);
    // The glyph leaves in the frame a commit drops the link.
    assert_eq!(s.set_style_text(StyleField::FillColor, "#336699"), Ok(true));
    assert_eq!(side(&mut s, "fill")["thread"], serde_json::Value::Null);
    // The old button names the thread it restores.
    s.undo();
    assert_eq!(side(&mut s, "fill")["thread"]["code"], "1147");

    // Two squares: one with a thread, one without.
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(100.0, 0.0), false);
    s.pointer_up(pt(120.0, 20.0), false, false);
    s.set_tool(Tool::Select);
    key(&mut s, "a", true);
    assert_eq!(s.selected_object_count(), 2);
    let fill = side(&mut s, "fill");
    assert_eq!(fill["threadsDiffer"], true);
    assert_eq!(fill["thread"], serde_json::Value::Null);
}
