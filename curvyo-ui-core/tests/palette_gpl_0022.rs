//! `.gpl` import and export (`specs/0022-color-management` criteria 25 to 32, 34, 35, 39, 40, 47,
//! 48, 52, 54, 55): the tolerant reader on hand-made fixtures, the writer byte for byte, the
//! flattening, the round trips as properties.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::path::PathBuf;

use curvyo_document_core::Color;
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_gpl::{
    GplError, GplReport, MAX_GPL_BYTES, flatten, gpl_file_name, read_gpl, read_gpl_text, write_gpl,
};
use curvyo_ui_core::palette_record::PaletteEntry;
use proptest::prelude::*;

fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/gpl")
        .join(name)
}

fn bytes(name: &str) -> Vec<u8> {
    std::fs::read(path(name)).unwrap()
}

fn golden(name: &str, text: &str) {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(path(name), text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(path(name)).unwrap(),
        text,
        "{name} differs"
    );
}

fn swatch(r: u8, g: u8, b: u8, alpha: u8) -> Swatch {
    Swatch {
        color: Color { r, g, b },
        alpha,
    }
}

fn entry(r: u8, g: u8, b: u8) -> PaletteEntry {
    PaletteEntry::plain(swatch(r, g, b, 255))
}

fn named(r: u8, g: u8, b: u8, name: &str) -> PaletteEntry {
    PaletteEntry {
        name: Some(name.to_owned()),
        ..entry(r, g, b)
    }
}

#[test]
fn a_gimp_layout_file_reads_with_its_name_and_the_names_of_its_colours() {
    let read = read_gpl(&bytes("gimp_layout.gpl"), "gimp_layout.gpl").unwrap();
    assert_eq!(read.name, "Workshop sample");
    assert_eq!(
        read.entries,
        [
            named(47, 111, 238, "Blue one"),
            named(211, 47, 47, "Red one"),
            named(0, 0, 0, "Black")
        ]
    );
    assert!(!read.report.skipped());
}

#[test]
fn an_inkscape_layout_with_comments_and_blank_lines_reads() {
    let read = read_gpl(&bytes("inkscape_layout.gpl"), "x.gpl").unwrap();
    assert_eq!(read.name, "Sample Inkscape style");
    assert_eq!(read.entries.len(), 3);
    assert_eq!(read.entries[2], named(0, 0, 255, "Blue sky"));
    assert_eq!(read.entries[1].name.as_deref(), Some("Green"));
    assert!(!read.report.skipped());
}

#[test]
fn a_chart_over_the_limit_counts_each_line_once_in_order() {
    let mut text = String::from("GIMP Palette\nName: Big chart\n");
    for n in 0..600u32 {
        let _ = writeln!(text, "{} {} 0\tThread {n}", n % 256, n / 256);
    }
    let read = read_gpl_text(&text, "chart.gpl").unwrap();
    assert_eq!(read.entries.len(), 512);
    assert_eq!(read.report.beyond, 88);
    // The fixture chart: 30 distinct, 2 duplicates and a stray line; all 30 fit the limit.
    let read = read_gpl(&bytes("chart_over_20.gpl"), "chart.gpl").unwrap();
    assert_eq!(read.entries.len(), 30);
    assert_eq!(
        read.report,
        GplReport {
            unreadable: 1,
            duplicates: 2,
            beyond: 0,
            names_cut: 0,
        }
    );
    assert_eq!(read.entries[0].name.as_deref(), Some("Thread 1000"));
}

#[test]
fn crlf_and_a_byte_order_mark_are_accepted() {
    let read = read_gpl(&bytes("crlf_bom.gpl"), "x.gpl").unwrap();
    assert_eq!(read.name, "Windows file");
    assert_eq!(
        read.entries,
        [named(10, 20, 30, "One"), named(40, 50, 60, "Two")]
    );
}

#[test]
fn without_a_name_line_the_file_name_without_its_extension_names_it() {
    let read = read_gpl(&bytes("no_name.my.palette.gpl"), "no_name.my.palette.gpl").unwrap();
    assert_eq!(read.name, "no_name.my.palette");
    assert_eq!(read.entries, [entry(1, 2, 3), entry(4, 5, 6)]);
}

#[test]
fn a_wrong_first_line_an_empty_file_and_no_colours_are_refused() {
    assert_eq!(
        read_gpl(&bytes("wrong_first_line.gpl"), "a.gpl"),
        Err(GplError::NotAPalette)
    );
    assert_eq!(
        read_gpl(&bytes("empty.gpl"), "a.gpl"),
        Err(GplError::NotAPalette)
    );
    assert_eq!(
        read_gpl(&bytes("no_colours.gpl"), "a.gpl"),
        Err(GplError::NoColours)
    );
    assert_eq!(GplError::NotAPalette.to_string(), "Not a GIMP palette.");
    assert_eq!(GplError::TooLarge.to_string(), "File is too large.");
    assert_eq!(
        GplError::NoColours.to_string(),
        "No colors found in the file."
    );
}

#[test]
fn values_over_255_a_fourth_number_and_a_late_header_line() {
    let read = read_gpl(&bytes("bad_values.gpl"), "a.gpl").unwrap();
    assert_eq!(read.name, "Bad values");
    assert_eq!(read.report.unreadable, 4);
    // The fourth number starts the colour's name.
    assert_eq!(
        read.entries,
        [
            named(1, 2, 3, "4 fourth number is the name"),
            entry(7, 8, 9)
        ]
    );
}

#[test]
fn a_name_over_40_characters_is_cut_and_counted_and_a_hex_name_is_no_name() {
    let long = "n".repeat(45);
    let text = format!("GIMP Palette\n1 2 3\t{long}\n4 5 6\t040506\n7 8 9\t  \n");
    let read = read_gpl_text(&text, "a.gpl").unwrap();
    assert_eq!(
        read.entries[0].name.as_deref(),
        Some("n".repeat(40).as_str())
    );
    assert_eq!(read.report.names_cut, 1);
    assert_eq!(
        read.entries[1].name, None,
        "the hex of the entry is no name"
    );
    assert_eq!(read.entries[2].name, None);
}

#[test]
fn a_file_over_256_kib_is_refused_and_one_bad_byte_is_not() {
    let big = vec![b' '; MAX_GPL_BYTES + 1];
    assert_eq!(read_gpl(&big, "a.gpl"), Err(GplError::TooLarge));
    let mut latin1 = b"GIMP Palette\n1 2 3\tCaf".to_vec();
    latin1.push(0xE9);
    latin1.push(b'\n');
    assert_eq!(read_gpl(&latin1, "a.gpl").unwrap().entries.len(), 1);
    let mut at_limit = b"GIMP Palette\n1 2 3\n".to_vec();
    at_limit.resize(MAX_GPL_BYTES, b'\n');
    assert!(read_gpl(&at_limit, "a.gpl").is_ok());
}

#[test]
fn flattening_onto_white_follows_the_integer_rule() {
    // Criterion 54 (the example is corrected in ADR 1v1w): #2F6FEE at alpha 0x50.
    assert_eq!(
        flatten(swatch(0x2F, 0x6F, 0xEE, 0x50)),
        Color {
            r: 190,
            g: 210,
            b: 250
        }
    );
    assert_eq!(
        flatten(swatch(10, 20, 30, 0)),
        Color {
            r: 255,
            g: 255,
            b: 255
        }
    );
    assert_eq!(
        flatten(swatch(10, 20, 30, 255)),
        Color {
            r: 10,
            g: 20,
            b: 30
        }
    );
}

#[test]
fn the_export_of_twenty_entries_is_byte_for_byte_gimps_layout() {
    let entries: Vec<PaletteEntry> = (0..20u8).map(|n| entry(n * 12, 255 - n * 12, n)).collect();
    let file = write_gpl("Twenty", &entries);
    golden("export_20.gpl", &file.text);
    assert_eq!(file.flattened, 0);
    assert!(
        file.text
            .starts_with("GIMP Palette\nName: Twenty\nColumns: 10\n#\n  0 255   0\t00FF00\n")
    );
    assert!(!file.text.contains('\r') && !file.text.starts_with('\u{feff}'));
}

#[test]
fn the_export_flattens_translucent_entries_and_carries_their_rgba() {
    let entries = [
        named(211, 47, 47, "Red 700"),
        PaletteEntry::plain(swatch(0x2F, 0x6F, 0xEE, 0x50)),
        PaletteEntry::plain(swatch(4, 5, 6, 0)),
        PaletteEntry {
            maker: Some("Madeira Polyneon".to_owned()),
            code: Some("1147".to_owned()),
            ..entry(177, 5, 37)
        },
    ];
    let file = write_gpl("With\talpha\n", &entries);
    golden("export_flattened.gpl", &file.text);
    assert_eq!(file.flattened, 2);
    assert!(file.text.contains("Name: With alpha \n"));
    assert!(
        file.text
            .contains("# curvyo: entry rgba=2F6FEE50\n190 210 250\t2F6FEE\n")
    );
    assert!(
        file.text
            .contains("# curvyo: entry maker=Madeira%20Polyneon code=1147\n")
    );
    // Curvyo restores the opacity, maker and code exactly (criterion 55) ...
    let back = read_gpl_text(&file.text, "x.gpl").unwrap();
    assert_eq!(back.entries[1].swatch, swatch(0x2F, 0x6F, 0xEE, 0x50));
    assert_eq!(back.entries[3].maker.as_deref(), Some("Madeira Polyneon"));
    assert_eq!(back.entries[3].code.as_deref(), Some("1147"));
    // ... any other program reads the flattened colour: a recoloured line imports opaque.
    let recoloured = file.text.replace("190 210 250", "  1   2   3");
    let plain = read_gpl_text(&recoloured, "x.gpl").unwrap();
    assert_eq!(plain.entries[1].swatch, swatch(1, 2, 3, 255));
}

#[test]
fn the_proposed_file_name_replaces_the_forbidden_characters() {
    assert_eq!(gpl_file_name("Workshop"), "Workshop.gpl");
    assert_eq!(
        gpl_file_name("a/b\\c:d*e?f\"g<h>i|j"),
        "a_b_c_d_e_f_g_h_i_j.gpl"
    );
}

/// The thread's CPU time (Linux schedstat); never a wall clock where the file exists (CLAUDE.md §5).
fn thread_cpu() -> std::time::Duration {
    let ns = std::fs::read_to_string("/proc/thread-self/schedstat")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok());
    std::time::Duration::from_nanos(ns.unwrap_or(0))
}

#[test]
fn a_256_kib_file_of_distinct_colours_is_read_in_one_linear_pass() {
    let mut text = String::from("GIMP Palette\n");
    let mut n = 0u32;
    while text.len() < MAX_GPL_BYTES - 16 {
        let _ = writeln!(text, "{} {} {}", n >> 16 & 255, n >> 8 & 255, n & 255);
        n += 1;
    }
    assert!(n > 20_000, "{n} distinct lines");
    let started = thread_cpu();
    let read = read_gpl(text.as_bytes(), "big.gpl").unwrap();
    let spent = thread_cpu().saturating_sub(started);
    assert_eq!(read.entries.len(), 512);
    assert_eq!(read.report.beyond, usize::try_from(n).unwrap() - 512);
    assert_eq!(read.report.duplicates, 0);
    assert!(spent < std::time::Duration::from_millis(500), "{spent:?}");
}

fn entry_strategy() -> impl Strategy<Value = PaletteEntry> {
    (
        any::<[u8; 4]>(),
        proptest::option::of("[A-Za-z0-9 ]{1,40}"),
        proptest::option::of("[A-Za-z0-9 %=]{1,40}"),
        proptest::option::of("[A-Za-z0-9 ]{1,24}"),
    )
        .prop_map(|([r, g, b, a], name, maker, code)| PaletteEntry {
            swatch: swatch(r, g, b, a),
            name: name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()),
            maker: maker.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()),
            code: code.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()),
        })
}

proptest! {
    #[test]
    fn export_then_import_returns_the_same_entries_in_order(
        raw in proptest::collection::vec(entry_strategy(), 1..=20)
    ) {
        // A palette never holds one entry twice, and a name that is the entry's hex is no name.
        let mut entries: Vec<PaletteEntry> = Vec::new();
        for mut e in raw {
            if e.name.as_deref().is_some_and(|n| {
                n.eq_ignore_ascii_case(&format!("{:02X}{:02X}{:02X}", e.swatch.color.r, e.swatch.color.g, e.swatch.color.b))
            }) {
                e.name = None;
            }
            if !entries.iter().any(|held| held.same_as(&e)) {
                entries.push(e);
            }
        }
        let file = write_gpl("Round trip", &entries);
        let read = read_gpl_text(&file.text, "x.gpl").unwrap();
        prop_assert_eq!(read.entries, entries);
        prop_assert!(!read.report.skipped());
    }
}

#[test]
fn an_empty_export_has_no_colours_to_read_back() {
    let file = write_gpl("Empty", &[]);
    assert_eq!(read_gpl_text(&file.text, "x.gpl"), Err(GplError::NoColours));
}
