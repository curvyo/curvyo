//! Palette copies in the project and palettes extensions provide (`specs/0022-color-management`
//! R7 and R8, criteria 68 to 76, ADR pbzb, ADR r5pn). The provider is a test extension.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    missing_docs
)]

use std::path::PathBuf;
use std::sync::OnceLock;

use curvyo_document_core::Point;
use curvyo_editor_wasm::{ColourSide, PaletteWrite, Session, Tool};
use curvyo_extension_core::{Extension, Manifest, ProvidedEntry, ProvidedPalette};
use curvyo_ui_core::colour_swatch::Swatch;
use serde_json::Value;

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn ready() -> Session {
    let mut s = Session::new(1);
    s.set_tool(Tool::Rectangle);
    s.pointer_down(pt(0.0, 0.0), false);
    s.pointer_up(pt(20.0, 20.0), false, false);
    select_square(&mut s);
    s.colour_history_saved();
    s.load_colour_history(None);
    s.take_palette_outbox();
    s
}

fn select_square(s: &mut Session) {
    s.set_tool(Tool::Select);
    s.escape();
    s.pointer_hover(pt(-15.0, -30.0), false, false);
    s.pointer_down(pt(-15.0, -30.0), false);
    s.pointer_hover(pt(35.0, 30.0), false, false);
    s.pointer_up(pt(35.0, 30.0), false, false);
    assert_eq!(s.selected_object_count(), 1);
}

fn swatch(hex: &str) -> Swatch {
    Swatch::from_hex(hex).unwrap()
}

fn blocks(s: &mut Session) -> Value {
    serde_json::from_str(&s.colour_blocks_json()).unwrap()
}

fn palette<'a>(view: &'a Value, id: &str) -> Option<&'a Value> {
    view["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == id)
}

/// A user palette "Palette 1" holding `hexes`, returned with its id.
fn user_palette(s: &mut Session, hexes: &[&str], now: u64) -> String {
    let id = s.new_palette(now).unwrap();
    for hex in hexes {
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch(hex)));
        s.add_current_colour(ColourSide::Fill, now).unwrap();
    }
    id
}

// ------------------------------------------------------------------------- the test extension

fn many() -> &'static [ProvidedEntry] {
    static LIST: OnceLock<Vec<ProvidedEntry>> = OnceLock::new();
    LIST.get_or_init(|| {
        (0..600u32)
            .map(|n| {
                let n = n + 1;
                ProvidedEntry {
                    rgba: [
                        u8::try_from(n % 251).unwrap(),
                        u8::try_from(n / 251).unwrap(),
                        7,
                        255,
                    ],
                    name: None,
                    code: Some(Box::leak(format!("C{n}").into_boxed_str())),
                }
            })
            .collect()
    })
}

static SMALL: [ProvidedEntry; 2] = [
    ProvidedEntry {
        rgba: [200, 10, 20, 255],
        name: Some("Red"),
        code: Some("1147"),
    },
    ProvidedEntry {
        rgba: [10, 20, 30, 255],
        name: None,
        code: Some("1005"),
    },
];

fn charts() -> &'static [ProvidedPalette] {
    static LIST: OnceLock<Vec<ProvidedPalette>> = OnceLock::new();
    LIST.get_or_init(|| {
        vec![
            ProvidedPalette {
                id: "small",
                name: "Small chart",
                maker: Some("Acme"),
                entries: &SMALL,
            },
            ProvidedPalette {
                id: "big",
                name: "Big chart",
                maker: Some("Acme"),
                entries: many(),
            },
        ]
    })
}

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
        charts()
    }
}
static CHARTS: Charts = Charts;
static PROVIDERS: [&dyn Extension; 1] = [&CHARTS];

// -------------------------------------------------------------------------------- R7

#[test]
fn a_palette_is_copied_into_the_project_only_once_one_of_its_colours_was_applied() {
    let mut s = ready();
    let id = user_palette(&mut s, &["#112233FF", "#445566FF"], 1000);
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#778899FF")));
    s.pack_for_save().unwrap();
    assert!(
        s.document_palette_copies().is_empty(),
        "an applied history colour, not a palette entry, writes no copy"
    );
    assert!(s.apply_palette_entry(ColourSide::Fill, &id, 0));
    assert!(s.document_palette_copies().is_empty(), "written at save");
    s.pack_for_save().unwrap();
    let copies = s.document_palette_copies();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].0, id);
}

#[test]
fn a_project_opened_without_the_palette_lists_the_copy_read_only_and_apply_works() {
    let mut s = ready();
    let id = user_palette(&mut s, &["#112233FF", "#445566FF"], 1000);
    assert!(s.apply_palette_entry(ColourSide::Fill, &id, 0));
    let bytes = s.pack_for_save().unwrap();

    let mut other = Session::open(2, &bytes).unwrap();
    other.load_palettes(&[], &[], true, None);
    let view = blocks(&mut other);
    let entry = palette(&view, &id).expect("the copy is listed");
    assert_eq!(entry["origin"], "project");
    assert_eq!(entry["cause"], "Only in this project");
    assert_eq!(entry["name"], "Palette 1");
    assert_eq!(entry["entries"].as_array().unwrap().len(), 2);
    assert!(other.select_palette(&id));
    let view = blocks(&mut other);
    assert_eq!(view["active"], id.as_str());
    assert_eq!(view["fill"]["addCause"], "Only in this project");
    assert!(
        other.take_palette_outbox().is_empty(),
        "choosing it writes nothing"
    );
    assert!(
        other.add_current_colour(ColourSide::Fill, 5).is_err(),
        "read-only"
    );
    assert!(other.rename_palette(&id, "x", 5).is_err());
    assert!(other.delete_palette(&id).is_err());
    assert!(other.remove_palette_entry(&id, 0, 5).is_err());
    select_square(&mut other);
    assert!(other.apply_palette_entry(ColourSide::Fill, &id, 1));
    // Without Add to my palettes nothing reaches the library.
    assert!(
        other
            .take_palette_outbox()
            .iter()
            .all(|w| matches!(w, PaletteWrite::History { .. })),
        "only the app history is written"
    );
}

#[test]
fn add_to_my_palettes_writes_the_copy_with_its_id_and_the_library_version_then_wins() {
    let mut s = ready();
    let id = user_palette(&mut s, &["#112233FF", "#445566FF"], 1000);
    assert!(s.apply_palette_entry(ColourSide::Fill, &id, 0));
    let bytes = s.pack_for_save().unwrap();

    let mut other = Session::open(2, &bytes).unwrap();
    other.load_palettes(&[], &[], true, None);
    assert_eq!(other.add_to_my_palettes(&id, 5000).unwrap(), id);
    let writes = other.take_palette_outbox();
    assert!(
        writes
            .iter()
            .any(|w| matches!(w, PaletteWrite::Write { id: written, .. } if *written == id)),
        "the library gets the palette with its id"
    );
    let view = blocks(&mut other);
    let listed: Vec<&Value> = view["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["id"] == id.as_str())
        .collect();
    assert_eq!(listed.len(), 1, "not shown twice");
    assert_eq!(listed[0]["origin"], "library");
    assert!(other.add_to_my_palettes(&id, 6000).is_err());
}

#[test]
fn saving_refreshes_a_copy_from_a_newer_library_version_never_an_older_one() {
    let mut s = ready();
    let id = user_palette(&mut s, &["#112233FF"], 1000);
    assert!(s.apply_palette_entry(ColourSide::Fill, &id, 0));
    s.pack_for_save().unwrap();
    let first = s.document_palette_copies()[0].1.clone();
    // The palette grows in the library: the next save refreshes the copy.
    assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#AABBCCFF")));
    s.add_current_colour(ColourSide::Fill, 2000).unwrap();
    s.pack_for_save().unwrap();
    let second = s.document_palette_copies()[0].1.clone();
    assert_ne!(first, second);
    assert!(second.contains("AABBCC") || second.contains("170 187 204"));
    // A member whose library holds the older version never overwrites the newer copy.
    let bytes = s.pack_for_save().unwrap();
    let mut older = Session::open(2, &bytes).unwrap();
    older.load_palettes(&[(format!("{id}.gpl"), first.clone())], &[], true, None);
    older.pack_for_save().unwrap();
    assert_eq!(older.document_palette_copies()[0].1, second);
}

#[test]
fn undo_and_redo_never_remove_a_copy_and_an_unused_palette_is_never_written() {
    let mut s = ready();
    let used = user_palette(&mut s, &["#112233FF"], 1000);
    let unused = user_palette(&mut s, &["#445566FF"], 2000);
    assert!(s.apply_palette_entry(ColourSide::Fill, &used, 0));
    s.pack_for_save().unwrap();
    s.undo();
    s.undo();
    s.redo();
    s.pack_for_save().unwrap();
    let ids: Vec<String> = s
        .document_palette_copies()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(ids, [used]);
    assert!(!ids.contains(&unused));
}

// -------------------------------------------------------------------------------- R8

#[test]
fn a_provided_palette_is_listed_after_the_user_palettes_read_only_with_its_lock_cause() {
    let mut s = ready();
    s.set_palette_providers(&PROVIDERS);
    let user = user_palette(&mut s, &["#112233FF"], 1000);
    let view = blocks(&mut s);
    let ids: Vec<&str> = view["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [user.as_str(), "test.charts/small", "test.charts/big"]);
    let small = palette(&view, "test.charts/small").unwrap();
    assert_eq!(small["origin"], "provided");
    assert_eq!(small["cause"], "Provided by Charts");
    assert_eq!(small["entries"][0]["maker"], "Acme");
    assert_eq!(small["entries"][0]["code"], "1147");
    assert_eq!(small["entries"][0]["name"], "Red");
    assert!(s.select_palette("test.charts/small"));
    let view = blocks(&mut s);
    assert_eq!(view["active"], "test.charts/small");
    assert_eq!(view["fill"]["addCause"], "Provided by Charts");
    assert_eq!(view["pickCause"], "Provided by Charts");
    assert!(s.add_current_colour(ColourSide::Fill, 5).is_err());
    assert!(s.remove_palette_entry("test.charts/small", 0, 5).is_err());
    assert!(s.move_palette_entry("test.charts/small", 0, 1, 5).is_err());
    assert!(s.rename_palette("test.charts/small", "x", 5).is_err());
    assert!(s.delete_palette("test.charts/small").is_err());
    // Not in the library, not stored, not counted.
    assert!(s.take_palette_outbox().iter().all(|w| !matches!(
        w,
        PaletteWrite::Write { id, .. } if id.starts_with("test.charts")
    )));
}

#[test]
fn copy_keeps_the_first_512_and_reports_the_rest_and_apply_and_export_work() {
    let mut s = ready();
    s.set_palette_providers(&PROVIDERS);
    let copy = s.copy_palette("test.charts/big", 3000).unwrap();
    assert_eq!(s.take_copy_beyond(), 88);
    assert_eq!(s.take_copy_beyond(), 0, "once");
    let view = blocks(&mut s);
    let made = palette(&view, &copy).unwrap();
    assert_eq!(made["origin"], "library");
    assert_eq!(made["entries"].as_array().unwrap().len(), 512);
    assert_eq!(made["entries"][0]["maker"], "Acme");
    assert_eq!(made["entries"][0]["code"], "C1");
    assert_eq!(made["name"], "Big chart copy");

    let small = s.copy_palette("test.charts/small", 3100).unwrap();
    assert_eq!(s.take_copy_beyond(), 0);
    assert!(s.palette_store_text(&small).is_some());

    assert!(s.apply_palette_entry(ColourSide::Fill, "test.charts/small", 0));
    let export = s.export_gpl("test.charts/small").unwrap();
    assert!(export.text.contains("Small chart"));
    // Add to my palettes of a provided palette is a Copy with a fresh id.
    let added = s.add_to_my_palettes("test.charts/small", 3200).unwrap();
    assert_ne!(added, "test.charts/small");
}

#[test]
fn applying_a_provided_entry_keeps_a_project_copy_that_outlives_a_disabled_extension() {
    let mut s = ready();
    s.set_palette_providers(&PROVIDERS);
    assert!(s.apply_palette_entry(ColourSide::Fill, "test.charts/small", 0));
    let bytes = s.pack_for_save().unwrap();
    let mut other = Session::open(2, &bytes).unwrap();
    other.load_palettes(&[], &[], true, None);
    other.set_palette_providers(&PROVIDERS);
    other.set_extension_enabled("test.charts", false);
    let view = blocks(&mut other);
    let shown = palette(&view, "test.charts/small").expect("shown from the project copy");
    assert_eq!(shown["origin"], "project");
    assert!(
        palette(&view, "test.charts/big").is_none(),
        "the extension's list is gone"
    );
    // The colour and its link stay on the object.
    assert_eq!(shown["entries"][0]["code"], "1147");
}

/// `CURVYO_WRITE_FIXTURES=1` rewrites `palette_copies_v110.curvyo`: a project with the copy of a
/// user palette and of a provided one.
#[test]
fn the_v110_golden_holds_a_user_and_a_provided_copy_and_a_damaged_one_is_skipped() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/palette_copies_v110.curvyo");
    if std::env::var_os("CURVYO_WRITE_FIXTURES").is_some() {
        let mut s = ready();
        s.set_palette_providers(&PROVIDERS);
        let id = s.new_palette(1000).unwrap();
        assert!(s.apply_colour_swatch(ColourSide::Fill, swatch("#112233FF")));
        s.add_current_colour(ColourSide::Fill, 1000).unwrap();
        assert!(s.apply_palette_entry(ColourSide::Fill, &id, 0));
        assert!(s.apply_palette_entry(ColourSide::Fill, "test.charts/small", 0));
        std::fs::write(&path, s.pack_for_save().unwrap()).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    let mut s = Session::open(5, &bytes).unwrap();
    s.load_palettes(&[], &[], true, None);
    s.set_palette_providers(&[]);
    let view = blocks(&mut s);
    let origins: Vec<&str> = view["palettes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["origin"].as_str().unwrap())
        .collect();
    assert_eq!(origins, ["project", "project"]);
    assert_eq!(view["unreadable"], 0);
}

// ------------------------------------------------------------------- merge at write (M1)

#[test]
fn two_sessions_merge_their_history_and_copies_at_write_and_never_overwrite() {
    let mut a = ready();
    let id = user_palette(&mut a, &["#112233FF"], 1000);
    assert!(a.apply_palette_entry(ColourSide::Fill, &id, 0));
    let first = a.pack_for_save().unwrap();

    // Another member opens the saved file, records a colour and saves.
    let mut b = Session::open(2, &first).unwrap();
    select_square(&mut b);
    assert!(b.apply_colour_swatch(ColourSide::Fill, swatch("#778899FF")));
    let second = b.pack_for_save().unwrap();

    // The first member still holds the older file in memory: records, and sees the other's entry
    // once the file it holds is the newer one.
    let mut a2 = Session::open(3, &first).unwrap();
    select_square(&mut a2);
    assert!(a2.apply_colour_swatch(ColourSide::Fill, swatch("#AABBCCFF")));
    let merged = a2.pack_for_save().unwrap();
    assert_eq!(
        Session::open(4, &merged).unwrap().project_colour_history(),
        ["#AABBCCFF", "#112233FF"],
        "the file a2 opened held only its own older entries"
    );

    // A session that opened the newer file keeps the other member's entries when it writes.
    let mut c = Session::open(5, &second).unwrap();
    select_square(&mut c);
    assert!(c.apply_colour_swatch(ColourSide::Fill, swatch("#010203FF")));
    assert_eq!(
        c.project_colour_history(),
        ["#010203FF", "#778899FF", "#112233FF"]
    );
    let saved = c.pack_for_save().unwrap();
    assert_eq!(
        Session::open(6, &saved).unwrap().project_colour_history(),
        ["#010203FF", "#778899FF", "#112233FF"]
    );
    // The noted entries are forgotten after the write: a second save adds nothing.
    assert_eq!(c.project_colour_history().len(), 3);
}

#[test]
fn a_noted_copy_never_overwrites_a_newer_copy_in_the_file() {
    let mut a = ready();
    let id = user_palette(&mut a, &["#112233FF"], 1000);
    assert!(a.apply_palette_entry(ColourSide::Fill, &id, 0));
    // The older library text is noted; the file meanwhile gets a newer copy from another member.
    let older = a.palette_store_text(&id).unwrap();
    assert!(a.apply_colour_swatch(ColourSide::Fill, swatch("#445566FF")));
    a.add_current_colour(ColourSide::Fill, 2000).unwrap();
    let mut b = Session::open(2, &a.pack_for_save().unwrap()).unwrap();
    b.load_palettes(&[], &[], true, None);
    let newer = b.document_palette_copies()[0].1.clone();
    assert_ne!(newer, older);
    // `a` noted nothing since; a stale noted text for the same id must not win.
    let mut c = Session::open(3, &a.pack_for_save().unwrap()).unwrap();
    c.load_palettes(&[(format!("{id}.gpl"), older)], &[], true, None);
    select_square(&mut c);
    assert!(c.apply_palette_entry(ColourSide::Fill, &id, 0));
    c.pack_for_save().unwrap();
    assert_eq!(c.document_palette_copies()[0].1, newer);
}

#[test]
fn a_damaged_copy_is_counted_and_a_good_one_still_shows() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-document-core/tests/fixtures/project_damaged_v110.curvyo");
    let mut s = Session::open(9, &std::fs::read(path).unwrap()).unwrap();
    s.load_palettes(&[], &[], true, None);
    let view = blocks(&mut s);
    assert_eq!(view["unreadable"], 1);
    assert_eq!(view["palettes"].as_array().unwrap().len(), 1);
    assert_eq!(view["palettes"][0]["name"], "Good");
    assert_eq!(view["projectHistory"][0], "#112233FF");
    assert_eq!(view["projectHistory"].as_array().unwrap().len(), 2);
}
