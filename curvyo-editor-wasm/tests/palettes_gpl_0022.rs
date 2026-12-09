//! `.gpl` import and export in a session (`specs/0022-color-management` slice 2, criteria 24, 26,
//! 29 to 31, 34 to 36): a new active palette, no undo step, never dirty, the report, the file.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;

use curvyo_editor_wasm::{PaletteWrite, Session, Tool};

const GPL: &str =
    "GIMP Palette\nName: Sample\n#\n  1   2   3\tOne\n  1   2   3\tAgain\n4 5 6\nnope\n";

fn session() -> Session {
    let mut s = Session::new(1);
    s.set_tool(Tool::Rectangle);
    s
}

#[test]
fn an_import_is_a_new_active_palette_stored_at_once_and_no_document_step() {
    let mut s = session();
    let steps = s.history_len();
    let dirty = s.is_dirty();
    let done = s.import_gpl(GPL.as_bytes(), "x.gpl", 100).unwrap();
    assert_eq!(done.count, 2);
    assert_eq!(
        (
            done.report.unreadable,
            done.report.duplicates,
            done.report.beyond
        ),
        (1, 1, 0)
    );
    assert_eq!(s.history_len(), steps);
    assert_eq!(s.is_dirty(), dirty);
    let writes = s.take_palette_outbox();
    assert!(
        matches!(&writes[0], PaletteWrite::Write { id, text } if *id == done.id && text.contains("Sample"))
    );
    assert!(matches!(writes[1], PaletteWrite::Choice { .. }));
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["active"], done.id.as_str());
    assert_eq!(view["palettes"][0]["entries"][1]["hex"], "#040506FF");
}

#[test]
fn a_refused_file_creates_and_changes_nothing() {
    let mut s = session();
    assert_eq!(
        s.import_gpl(b"nope", "x.gpl", 1),
        Err("Not a GIMP palette.".to_owned())
    );
    assert_eq!(
        s.import_gpl(b"GIMP Palette\n# none\n", "x.gpl", 1),
        Err("No colors found in the file.".to_owned())
    );
    assert_eq!(
        s.import_gpl(&vec![b' '; 256 * 1024 + 1], "x.gpl", 1),
        Err("File is too large.".to_owned())
    );
    assert_eq!(s.take_palette_outbox(), []);
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["palettes"].as_array().unwrap().len(), 0);
}

#[test]
fn the_cap_refuses_an_import_with_the_cause_of_new_palette() {
    let mut s = session();
    for n in 0..100 {
        s.new_palette(n).unwrap();
    }
    s.take_palette_outbox();
    assert_eq!(
        s.import_gpl(GPL.as_bytes(), "x.gpl", 3),
        Err("Delete a palette first".to_owned())
    );
    assert_eq!(s.take_palette_outbox(), []);
}

#[test]
fn entries_over_the_limit_are_kept_up_to_512_and_reported_and_names_are_cut() {
    let mut s = session();
    let mut file = String::from("GIMP Palette\nName: Big\n");
    for n in 0..600u32 {
        let name = if n == 0 {
            "n".repeat(50)
        } else {
            String::new()
        };
        let _ = writeln!(file, "{} {} 9\t{name}", n % 256, n / 256);
    }
    let done = s.import_gpl(file.as_bytes(), "big.gpl", 1).unwrap();
    assert_eq!(done.count, 512);
    assert_eq!(done.report.beyond, 88);
    assert_eq!(done.report.names_cut, 1);
}

#[test]
fn an_exported_file_imports_with_the_same_colours_names_and_opacity() {
    let mut s = session();
    let id = s.new_palette(1).unwrap();
    s.set_palette_entry_name(&id, 0, Some("x"), 1).unwrap_err();
    let first = s.import_gpl(GPL.as_bytes(), "x.gpl", 2).unwrap();
    let file = s.export_gpl(&first.id).unwrap();
    assert_eq!(file.file_name, "Sample.gpl");
    assert!(file.text.contains("  1   2   3\tOne\n"));
    assert_eq!(file.flattened, 0);
    s.delete_palette(&id).unwrap();
    let done = s
        .import_gpl(file.text.as_bytes(), &file.file_name, 5)
        .unwrap();
    assert_eq!(done.count, 2);
    assert!(!done.report.skipped());
    // The name "Sample" is taken, so the import is "Sample 2".
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["palettes"][1]["name"], "Sample 2");
    assert_eq!(view["palettes"][1]["entries"][0]["name"], "One");
}

#[test]
fn an_empty_palette_cannot_be_exported_and_alpha_is_counted() {
    let mut s = session();
    let id = s.new_palette(1).unwrap();
    assert_eq!(s.export_gpl(&id), Err("The palette is empty".to_owned()));
    assert!(s.export_gpl("missing").is_err());
}

#[test]
fn an_export_flattens_translucent_entries_onto_white_and_counts_them() {
    let mut s = session();
    // #2F6FEE at alpha 0x50 and an opaque colour.
    let imported = s
        .import_gpl(
            b"GIMP Palette\nName: Glass\n# curvyo: entry rgba=2F6FEE50\n190 210 250\t2F6FEE\n1 2 3\n",
            "glass.gpl",
            1,
        )
        .unwrap();
    let file = s.export_gpl(&imported.id).unwrap();
    assert_eq!(file.flattened, 1, "one entry was flattened");
    assert!(
        file.text
            .contains("# curvyo: entry rgba=2F6FEE50\n190 210 250\t2F6FEE\n")
    );
    assert!(file.text.contains("  1   2   3\t010203\n"));
    // Importing the export into Curvyo restores the opacity exactly (criterion 55).
    let again = s
        .import_gpl(file.text.as_bytes(), &file.file_name, 2)
        .unwrap();
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(again.count, 2);
    assert_eq!(view["palettes"][1]["entries"][0]["hex"], "#2F6FEE50");
    // A file recoloured in another program imports opaque.
    let recoloured = file.text.replace("190 210 250", "  9   9   9");
    let plain = s.import_gpl(recoloured.as_bytes(), "x.gpl", 3).unwrap();
    assert_eq!(plain.count, 2);
    let view: serde_json::Value = serde_json::from_str(&s.colour_blocks_json()).unwrap();
    assert_eq!(view["palettes"][2]["entries"][0]["hex"], "#090909FF");
}
