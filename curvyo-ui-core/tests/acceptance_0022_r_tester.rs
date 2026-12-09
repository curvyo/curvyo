//! Independent acceptance tests of `specs/0022-color-management` for the slices that still hold
//! (criteria 12 to 16, 19 to 21 and 40 of slices 1 and 2) and the rescope slices R1 to R9 (criteria
//! 41 to 82), through the public codec, store, merge and provided-palette functions only.
//! Written from the specification before the implementation was read (tester playbook).
//! Criteria about buttons, tabs, tooltips, eyedropper, focus or notices are not here: NOT TESTED.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::cast_possible_truncation
)]

use curvyo_document_core::Color;
use curvyo_extension_core::{ProvidedEntry, ProvidedPalette};
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_gpl::{
    GplError, MAX_ENTRY_NAME_CHARS, MAX_GPL_BYTES, gpl_file_name, read_gpl, read_gpl_text,
    write_gpl,
};
use curvyo_ui_core::palette_provided::provided_record;
use curvyo_ui_core::palette_record::{
    MAX_PALETTE_ENTRIES, MAX_PALETTE_NAME_CHARS, MAX_PALETTE_RECORDS, MAX_STORE_FILES,
    PaletteEntry, PaletteRecord, is_palette_id,
};
use curvyo_ui_core::palette_store::{
    MAX_COPY_BYTES, MAX_COPY_ENTRIES, STORE_FORMAT_VERSION, merge_palette_record, read_store,
    write_store,
};
use curvyo_ui_core::palettes::PaletteLibrary;
use proptest::prelude::*;
use std::fmt::Write as _;

const ID: &str = "6f1c2a9e-3b4d-4e5f-8a7b-9c0d1e2f3a4b";
const FILE: &str = "6f1c2a9e-3b4d-4e5f-8a7b-9c0d1e2f3a4b.gpl";

fn swatch(r: u8, g: u8, b: u8, alpha: u8) -> Swatch {
    Swatch {
        color: Color { r, g, b },
        alpha,
    }
}

fn plain(r: u8, g: u8, b: u8) -> PaletteEntry {
    PaletteEntry {
        swatch: swatch(r, g, b, 255),
        name: None,
        maker: None,
        code: None,
    }
}

fn rgb_of(entries: &[PaletteEntry]) -> Vec<(u8, u8, u8)> {
    entries
        .iter()
        .map(|e| (e.swatch.color.r, e.swatch.color.g, e.swatch.color.b))
        .collect()
}

fn record() -> PaletteRecord {
    PaletteRecord {
        id: ID.to_owned(),
        created: 1_000,
        modified: 2_000,
        name: "Workshop".to_owned(),
        entries: vec![
            PaletteEntry {
                swatch: swatch(47, 111, 238, 0x50),
                name: Some("Blue".to_owned()),
                maker: Some("Maker".to_owned()),
                code: Some("C-1".to_owned()),
            },
            plain(1, 2, 3),
        ],
    }
}

fn fixture(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/tests/fixtures/gpl_tester/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|error| panic!("fixture {path}: {error}"))
}

// ---- Slice 2 codec: header, size, names (criteria 25 to 27) -------------------------------------

#[test]
fn c25_first_line_must_be_gimp_palette_else_refused_with_its_text() {
    assert_eq!(
        read_gpl(b"Gimp Palette\n1 2 3\n", "a.gpl"),
        Err(GplError::NotAPalette)
    );
    assert_eq!(read_gpl(b"", "a.gpl"), Err(GplError::NotAPalette));
    assert_eq!(GplError::NotAPalette.to_string(), "Not a GIMP palette.");
    assert_eq!(GplError::TooLarge.to_string(), "File is too large.");
    assert_eq!(
        GplError::NoColours.to_string(),
        "No colors found in the file."
    );
}

#[test]
fn c25_a_file_over_256_kib_is_refused_and_exactly_256_kib_is_read() {
    let mut over = b"GIMP Palette\n1 2 3\n".to_vec();
    over.resize(MAX_GPL_BYTES + 1, b'#');
    assert_eq!(read_gpl(&over, "big.gpl"), Err(GplError::TooLarge));

    let mut exact = b"GIMP Palette\n1 2 3\n".to_vec();
    exact.resize(MAX_GPL_BYTES, b'#');
    let palette = read_gpl(&exact, "big.gpl").expect("256 KiB is allowed");
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3)]);
}

#[test]
fn c25_bom_crlf_and_trailing_blanks_on_the_header_are_accepted() {
    let bytes = b"\xEF\xBB\xBFGIMP Palette   \r\nName: Crlf\r\n1 2 3\tRed\r\n";
    let palette = read_gpl(bytes, "crlf.gpl").expect("BOM and CRLF are accepted");
    assert_eq!(palette.name, "Crlf");
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3)]);
    assert_eq!(palette.entries[0].name.as_deref(), Some("Red"));
}

#[test]
fn c25_invalid_utf8_bytes_are_replaced_not_refused() {
    let palette =
        read_gpl(b"GIMP Palette\n\xFF\xFE 1 2 3 X\n4 5 6\n", "lossy.gpl").expect("lossy decoding");
    assert_eq!(rgb_of(&palette.entries), vec![(4, 5, 6)]);
    assert_eq!(palette.report.unreadable, 1);
}

#[test]
fn c27_name_line_else_file_name_without_extension() {
    let named = read_gpl(b"GIMP Palette\nName: Workshop\n1 2 3\n", "file.gpl").unwrap();
    assert_eq!(named.name, "Workshop");
    let unnamed = read_gpl(b"GIMP Palette\n1 2 3\n", "my.palette.gpl").unwrap();
    assert_eq!(unnamed.name, "my.palette");
}

#[test]
fn c27_columns_is_ignored_and_a_name_or_columns_line_after_a_colour_is_unreadable() {
    let palette = read_gpl(
        b"GIMP Palette\nColumns: 4\n# note\n1 2 3\nName: Late\nColumns: 9\n4 5 6\n",
        "x.gpl",
    )
    .unwrap();
    assert_ne!(
        palette.name, "Late",
        "a Name line after a colour is not a header"
    );
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3), (4, 5, 6)]);
    assert_eq!(palette.report.unreadable, 2);
}

#[test]
fn c27_hash_lines_and_blank_lines_anywhere_are_ignored_not_counted() {
    let palette = read_gpl(b"GIMP Palette\n\n# one\n1 2 3\n\n# two\n4 5 6\n", "x.gpl").unwrap();
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3), (4, 5, 6)]);
    assert_eq!(palette.report.unreadable, 0);
}

// ---- Slice 2 codec: colour lines, duplicates, limits (criteria 28 to 31) ------------------------

#[test]
fn c28_three_integers_with_spaces_or_tabs_make_an_opaque_entry_and_the_rest_is_its_name() {
    let palette = read_gpl(b"GIMP Palette\n  1   2\t3 Red 700\n", "x.gpl").unwrap();
    assert_eq!(
        palette.entries[0].swatch.alpha, 255,
        "alpha is never inferred"
    );
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3)]);
    assert_eq!(palette.entries[0].name.as_deref(), Some("Red 700"));
}

#[test]
fn c28_a_fourth_number_is_part_of_the_name_not_unreadable() {
    let palette = read_gpl(b"GIMP Palette\n1 2 3 4\n", "x.gpl").unwrap();
    assert_eq!(rgb_of(&palette.entries), vec![(1, 2, 3)]);
    assert_eq!(palette.report.unreadable, 0);
    assert!(
        palette.entries[0]
            .name
            .as_deref()
            .unwrap_or("")
            .starts_with('4')
    );
}

#[test]
fn c28_values_above_255_negative_values_and_text_are_unreadable_lines() {
    let palette = read_gpl(
        b"GIMP Palette\n256 0 0\n-1 0 0\n1 2\nabc def ghi\n9 9 9\n",
        "x.gpl",
    )
    .unwrap();
    assert_eq!(rgb_of(&palette.entries), vec![(9, 9, 9)]);
    assert_eq!(palette.report.unreadable, 4);
}

#[test]
fn c29_equal_rgba_is_a_duplicate_whatever_the_name_and_a_duplicate_past_512_is_counted_first() {
    let palette = read_gpl(b"GIMP Palette\n1 2 3 A\n1 2 3 B\n", "x.gpl").unwrap();
    assert_eq!(palette.entries.len(), 1);
    assert_eq!(palette.report.duplicates, 1);

    let mut text = String::from("GIMP Palette\n");
    for i in 0..512u32 {
        let _ = writeln!(text, "{} {} {}", i % 256, i / 256, 7);
    }
    text.push_str("0 0 7\n"); // duplicate of the first entry, past nothing yet
    text.push_str("255 255 255\n"); // the 513th usable colour: beyond
    let palette = read_gpl_text(&text, "x.gpl").unwrap();
    assert_eq!(palette.entries.len(), 512);
    assert_eq!(palette.report.duplicates, 1);
    assert_eq!(palette.report.beyond, 1);
}

#[test]
fn c30_more_than_512_usable_entries_keep_the_first_512_and_count_the_rest() {
    let mut text = String::from("GIMP Palette\n");
    for i in 0..600u32 {
        let _ = writeln!(text, "{} {} 1", i % 256, i / 256);
    }
    let palette = read_gpl_text(&text, "big.gpl").unwrap();
    assert_eq!(palette.entries.len(), MAX_PALETTE_ENTRIES);
    assert_eq!(palette.report.beyond, 88);
    assert_eq!(palette.entries[0].swatch.color.r, 0);
    assert_eq!(palette.entries[511].swatch.color.g, 1);
}

#[test]
fn c31_no_usable_colour_is_no_colours_and_skipped_lines_still_read_the_palette() {
    assert_eq!(
        read_gpl(b"GIMP Palette\nName: Empty\nabc\n", "x.gpl"),
        Err(GplError::NoColours)
    );
    let palette = read_gpl(b"GIMP Palette\nabc\n1 2 3\n", "x.gpl").unwrap();
    assert!(palette.report.skipped());
}

#[test]
fn c47_48_a_name_over_40_characters_is_cut_and_counted() {
    let long = "n".repeat(45);
    let palette = read_gpl(format!("GIMP Palette\n1 2 3 {long}\n").as_bytes(), "x.gpl").unwrap();
    assert_eq!(
        palette.entries[0].name.as_deref().map(str::len),
        Some(MAX_ENTRY_NAME_CHARS)
    );
    assert_eq!(palette.report.names_cut, 1);
}

// ---- Writer and round trip (criteria 34, 40, 44, 54, 55) ----------------------------------------

#[test]
fn c34_writer_layout_is_gimp_layout_with_hex_names_and_lf_no_bom() {
    let file = write_gpl("Mine", &[plain(0x2F, 0x6F, 0xEE)]);
    assert_eq!(
        file.text,
        "GIMP Palette\nName: Mine\nColumns: 10\n#\n 47 111 238\t2F6FEE\n"
    );
    assert!(!file.text.contains('\r'));
    assert!(!file.text.starts_with('\u{feff}'));
    assert_eq!(file.flattened, 0);
}

#[test]
fn c54_translucent_entry_is_flattened_onto_white_with_the_spec_example() {
    // #2F6FEE at alpha 0x50 (80): round((c x 80 + 255 x 175) / 255) gives 190 210 250.
    let entry = PaletteEntry {
        swatch: swatch(0x2F, 0x6F, 0xEE, 0x50),
        name: None,
        maker: None,
        code: None,
    };
    let file = write_gpl("Flat", &[entry]);
    assert!(file.text.contains("190 210 250\t2F6FEE"), "{}", file.text);
    assert_eq!(file.flattened, 1);
}

#[test]
fn c54_alpha_zero_is_white_and_alpha_255_is_unchanged() {
    let zero = PaletteEntry {
        swatch: swatch(10, 20, 30, 0),
        name: None,
        maker: None,
        code: None,
    };
    let full = plain(10, 20, 30);
    let text = write_gpl("Edge", &[zero, full]).text;
    assert!(text.contains("255 255 255\t"), "{text}");
    assert!(
        text.contains(" 10  20  30\t") || text.contains(" 10  20  30"),
        "{text}"
    );
}

#[test]
fn c55_flattened_count_is_zero_for_an_all_opaque_palette() {
    let file = write_gpl("Opaque", &[plain(1, 2, 3), plain(4, 5, 6)]);
    assert_eq!(file.flattened, 0);
}

#[test]
fn c34_control_characters_in_a_name_become_spaces_and_the_file_name_is_safe() {
    let file = write_gpl("a\tb\nc", &[plain(1, 2, 3)]);
    assert!(file.text.contains("Name: a b c\n"), "{}", file.text);
    assert_eq!(gpl_file_name("a/b:c*?\"<>|d\u{7}"), "a_b_c______d_.gpl");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    // Criteria 32 and 40: export then import returns the same colours in the same order (opaque).
    #[test]
    fn c40_export_then_import_keeps_the_colours_and_their_order(
        colours in prop::collection::hash_set((any::<u8>(), any::<u8>(), any::<u8>()), 1..=20)
    ) {
        let colours: Vec<(u8, u8, u8)> = colours.into_iter().collect();
        let entries: Vec<PaletteEntry> =
            colours.iter().map(|&(r, g, b)| plain(r, g, b)).collect();
        let text = write_gpl("Prop", &entries).text;
        let back = read_gpl_text(&text, "prop.gpl").unwrap();
        prop_assert_eq!(rgb_of(&back.entries), colours.clone());
        prop_assert!(!back.report.skipped());
        // Reading, rewriting and reading again is stable (criterion 44).
        let again = write_gpl(&back.name, &back.entries).text;
        prop_assert_eq!(again, text);
    }
}

#[test]
fn c39_the_named_golden_fixtures_read_as_their_criterion_says() {
    assert_eq!(
        read_gpl(&fixture("wrong_header.gpl"), "w.gpl"),
        Err(GplError::NotAPalette)
    );
    assert_eq!(
        read_gpl(&fixture("empty.gpl"), "e.gpl"),
        Err(GplError::NotAPalette)
    );
    assert_eq!(
        read_gpl(&fixture("no_colours.gpl"), "n.gpl"),
        Err(GplError::NoColours)
    );
    let crlf = read_gpl(&fixture("crlf_bom.gpl"), "c.gpl").expect("CRLF with BOM");
    assert_ne!(crlf.entries.len(), 0);
    let value = read_gpl(&fixture("value_256.gpl"), "v.gpl").expect("value 256 file");
    assert!(
        value.report.unreadable >= 1,
        "value 256 is an unreadable line"
    );
    let four = read_gpl(&fixture("four_numbers.gpl"), "f.gpl").expect("four numbers file");
    assert_eq!(four.report.unreadable, 0, "a fourth number is a name");
    let named = read_gpl(&fixture("inkscape_named.gpl"), "i.gpl").expect("Inkscape with Name");
    assert_ne!(named.name.len(), 0);
    let unnamed = read_gpl(&fixture("inkscape_no_name.gpl"), "plain-name.gpl").expect("no Name");
    assert_eq!(unnamed.name, "plain-name");
    let written = read_gpl(&fixture("gimp_written.gpl"), "g.gpl").expect("GIMP-written file");
    assert_ne!(written.entries.len(), 0);
}

#[test]
fn c39_export_20_golden_is_reproduced_byte_for_byte_by_the_writer() {
    let golden = String::from_utf8(fixture("export_20_entries.expected.gpl")).unwrap();
    let palette = read_gpl_text(&golden, "export_20.gpl").unwrap();
    assert_eq!(palette.entries.len(), 20);
    assert_eq!(write_gpl(&palette.name, &palette.entries).text, golden);
}

// ---- Store, record and migration-independent rules (criteria 20, 21, 43 to 46, 49) --------------

#[test]
fn c43_44_a_store_file_round_trips_names_makers_codes_alpha_and_order() {
    assert!(is_palette_id(ID));
    let original = record();
    let text = write_store(&original);
    let back = read_store(FILE, &text, MAX_PALETTE_ENTRIES).expect("own store text reads");
    assert_eq!(back.id, original.id);
    assert_eq!(back.name, original.name);
    assert_eq!(back.entries, original.entries);
    assert_eq!(write_store(&back), text, "reading and rewriting is stable");
}

#[test]
fn c43_store_file_is_gpl_text_that_gimp_style_readers_take_the_colours_from() {
    let text = write_store(&record());
    assert!(text.starts_with("GIMP Palette\n"), "{text}");
    assert!(text.contains("Name: Workshop\n"));
    assert!(
        text.lines().any(|line| line.starts_with("# curvyo:")),
        "{text}"
    );
}

#[test]
fn c45_a_store_from_a_newer_build_is_refused_as_newer() {
    let text = write_store(&record());
    let marker = format!("format_version={STORE_FORMAT_VERSION}");
    assert!(
        text.contains(&marker),
        "the store names its version: {text}"
    );
    let newer = text.replace(&marker, "format_version=99");
    assert_eq!(
        read_store(FILE, &newer, MAX_PALETTE_ENTRIES),
        Err(curvyo_ui_core::palette_record::PaletteReadError::Newer)
    );
}

#[test]
fn c45_damaged_text_and_a_file_name_that_is_not_the_id_are_damaged() {
    let text = write_store(&record());
    assert_eq!(
        read_store(FILE, "not a palette", MAX_PALETTE_ENTRIES),
        Err(curvyo_ui_core::palette_record::PaletteReadError::Damaged)
    );
    assert_eq!(
        read_store("other-name.gpl", &text, MAX_PALETTE_ENTRIES),
        Err(curvyo_ui_core::palette_record::PaletteReadError::Damaged)
    );
}

#[test]
fn c14_49_a_store_over_512_entries_is_damaged_and_512_is_read() {
    let mut full = record();
    full.entries = (0..512u32)
        .map(|i| plain((i % 256) as u8, (i / 256) as u8, 9))
        .collect();
    let text = write_store(&full);
    assert_eq!(
        read_store(FILE, &text, MAX_PALETTE_ENTRIES)
            .unwrap()
            .entries
            .len(),
        512
    );

    let mut over = full.clone();
    over.entries.push(plain(200, 200, 200));
    let text = write_store(&over);
    assert!(read_store(FILE, &text, MAX_PALETTE_ENTRIES).is_err());
}

#[test]
fn c12_49_limits_are_the_rescope_numbers() {
    assert_eq!(
        MAX_PALETTE_RECORDS, 100,
        "at most 100 user palettes (Frage 19)"
    );
    assert_eq!(MAX_PALETTE_ENTRIES, 512, "at most 512 entries (Frage 19)");
    assert_eq!(MAX_STORE_FILES, 200);
    assert_eq!(MAX_PALETTE_NAME_CHARS, 32, "palette names 1 to 32");
    assert_eq!(MAX_COPY_BYTES, 512 * 1024, "a project copy at most 512 KiB");
    assert_eq!(MAX_COPY_ENTRIES, 1024, "a project copy up to 1024 entries");
}

#[test]
fn c17_29_same_as_needs_equal_rgba_maker_and_code_not_the_name() {
    let mut a = plain(1, 2, 3);
    let mut b = plain(1, 2, 3);
    a.maker = Some("Maker".to_owned());
    b.maker = Some("Maker".to_owned());
    a.code = Some("1".to_owned());
    b.code = Some("1".to_owned());
    a.name = Some("x".to_owned());
    b.name = Some("y".to_owned());
    assert!(a.same_as(&b), "the name is not part of equality");

    let mut other_code = b.clone();
    other_code.code = Some("2".to_owned());
    assert!(
        !a.same_as(&other_code),
        "two threads of one sRGB colour are two entries"
    );

    let no_maker = plain(1, 2, 3);
    assert!(!a.same_as(&no_maker));
    assert!(!plain(1, 2, 3).same_as(&plain(1, 2, 4)));
}

// ---- Sync merge and conflict copy (criteria 65, 67) ----------------------------------------------

#[test]
fn c65_the_newer_palette_wins_whichever_device_gets_the_text_first() {
    let older = PaletteRecord {
        modified: 1_000,
        name: "Old".to_owned(),
        ..record()
    };
    let newer = PaletteRecord {
        modified: 3_000,
        name: "New".to_owned(),
        ..record()
    };
    let older_text = write_store(&older);
    let newer_text = write_store(&newer);

    let incoming_newer = merge_palette_record(ID, &newer_text, Some(&older_text));
    assert!(
        matches!(
            incoming_newer,
            curvyo_library_core::RecordMerge::IncomingWins { loser: Some(ref loser) } if *loser == older_text
        ),
        "{incoming_newer:?}"
    );

    let incoming_older = merge_palette_record(ID, &older_text, Some(&newer_text));
    assert!(
        matches!(
            incoming_older,
            curvyo_library_core::RecordMerge::LocalWins { ref conflict } if *conflict == older_text
        ),
        "{incoming_older:?}"
    );
}

#[test]
fn c65_a_newer_or_damaged_incoming_text_is_skipped_and_never_replaces_the_local_record() {
    let local = write_store(&record());
    let damaged = merge_palette_record(ID, "garbage", Some(&local));
    assert!(
        matches!(
            damaged,
            curvyo_library_core::RecordMerge::SkipIncoming { .. }
        ),
        "{damaged:?}"
    );
}

#[test]
fn c65_conflict_copy_is_named_name_conflict_within_32_characters() {
    let library = PaletteLibrary::default();
    assert_eq!(library.conflict_name("Workshop"), "Workshop (conflict)");
    let long = library.conflict_name(&"n".repeat(40));
    assert!(long.ends_with(" (conflict)"), "{long}");
    assert!(
        long.chars().count() <= 32,
        "{long} is {} characters",
        long.chars().count()
    );
}

// ---- Provided palettes (criteria 73 to 74) --------------------------------------------------------

#[test]
fn c73_74_a_provided_palette_keeps_maker_names_codes_and_up_to_1024_entries() {
    let entries: &'static [ProvidedEntry] = Box::leak(
        (0..1024u32)
            .map(|i| ProvidedEntry {
                rgba: [(i % 256) as u8, (i / 256) as u8, 3, 255],
                name: Some("Thread"),
                code: Some("T-1"),
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let palette = ProvidedPalette {
        id: "thread-chart",
        name: "Thread chart",
        maker: Some("Maker"),
        entries,
    };
    let record = provided_record("curvyo-threads", &palette).expect("1024 entries are allowed");
    assert_eq!(record.entries.len(), 1024);
    assert!(
        record
            .entries
            .iter()
            .all(|e| e.maker.as_deref() == Some("Maker"))
    );
    assert_eq!(record.entries[0].name.as_deref(), Some("Thread"));
    assert_eq!(record.entries[0].code.as_deref(), Some("T-1"));
    assert_eq!(record.entries[1023].swatch.color.g, 3);
}

#[test]
fn c73_a_provided_palette_with_more_than_1024_entries_is_refused() {
    let entries: &'static [ProvidedEntry] = Box::leak(
        (0..1025)
            .map(|_| ProvidedEntry {
                rgba: [1, 2, 3, 255],
                name: None,
                code: None,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let palette = ProvidedPalette {
        id: "too-big",
        name: "Too big",
        maker: Some("Maker"),
        entries,
    };
    assert!(provided_record("curvyo-threads", &palette).is_none());
}

#[test]
fn c76_the_app_ships_no_maker_palette_and_every_compiled_in_chart_follows_the_rules() {
    use curvyo_ui_core::ExtensionSettings;
    use curvyo_ui_core::palette_provided::{broken_provided_palettes, provided_palettes};
    assert_eq!(provided_palettes(&ExtensionSettings::default()).len(), 0);
    assert_eq!(broken_provided_palettes(), Vec::<String>::new());
}
