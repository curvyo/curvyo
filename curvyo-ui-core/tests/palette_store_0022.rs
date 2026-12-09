//! The palette store (`specs/0022-color-management` R1, criteria 41 to 46, ADR 1v1w): the `.gpl`
//! store text with its goldens, every damage case, the format 1 migration, and the library without a
//! built-in palette.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashSet;
use std::path::PathBuf;

use curvyo_document_core::Color;
use curvyo_library_core::LibraryWrite;
use curvyo_ui_core::colour_swatch::Swatch;
use curvyo_ui_core::palette_record::{
    PaletteEntry, PaletteReadError, PaletteRecord, V1_MAX_ENTRIES, write_choice,
};
use curvyo_ui_core::palette_store::{migrate, read_store, write_store};
use curvyo_ui_core::palettes::{NameRefusal, PaletteLibrary, PaletteRefusal};
use proptest::prelude::*;

const ID: &str = "6f1c2a4e-9b3d-4c1a-8e2f-0a1b2c3d4e5f";
const B: &str = "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c";
const C: &str = "5d4e3f2a-1b0c-4a9d-8e7f-2c3b4a596875";
const MAX: usize = 512;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/palettes")
        .join(name)
}

fn text(name: &str) -> String {
    std::fs::read_to_string(fixture(name)).unwrap()
}

fn golden(name: &str, text: &str) {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(fixture(name), text).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(fixture(name)).unwrap(),
        text,
        "{name} differs"
    );
}

fn swatch(r: u8, g: u8, b: u8, a: u8) -> Swatch {
    Swatch {
        color: Color { r, g, b },
        alpha: a,
    }
}

fn plain(r: u8, g: u8, b: u8) -> PaletteEntry {
    PaletteEntry::plain(swatch(r, g, b, 255))
}

fn file() -> String {
    format!("{ID}.gpl")
}

fn record(name: &str, entries: Vec<PaletteEntry>) -> PaletteRecord {
    PaletteRecord {
        id: ID.to_owned(),
        created: 1_765_190_400_000,
        modified: 1_765_190_400_001,
        name: name.to_owned(),
        entries,
    }
}

fn rich() -> PaletteRecord {
    record(
        "Workshop",
        vec![
            plain(0, 0, 0),
            PaletteEntry {
                name: Some("Cardinal Red".to_owned()),
                maker: Some("Madeira Polyneon".to_owned()),
                code: Some("1147".to_owned()),
                ..plain(177, 5, 37)
            },
            PaletteEntry::plain(swatch(0x2F, 0x6F, 0xEE, 0x50)),
            PaletteEntry {
                name: Some("Blue 50 %".to_owned()),
                ..PaletteEntry::plain(swatch(0, 0, 255, 0x80))
            },
        ],
    )
}

#[test]
fn the_store_text_is_a_golden_and_reads_back_identically() {
    for (name, rec) in [
        ("store_rich.gpl", rich()),
        ("store_empty.gpl", record("Empty", vec![])),
    ] {
        let written = write_store(&rec);
        golden(name, &written);
        let read = read_store(&file(), &text(name), MAX).unwrap();
        assert_eq!(read, rec);
        // read, write, read is the identity.
        assert_eq!(write_store(&read), text(name));
    }
    let store = text("store_rich.gpl");
    assert!(store.contains("# curvyo: palette format_version=2 id=6f1c2a4e"));
    assert!(store.contains("# curvyo: entry rgba=2F6FEE50\n190 210 250\t2F6FEE\n"));
    assert!(store.contains(
        "# curvyo: entry maker=Madeira%20Polyneon code=1147\n177   5  37\tCardinal Red\n"
    ));
}

#[test]
fn a_store_file_is_still_a_gpl_other_programs_read() {
    let read =
        curvyo_ui_core::palette_gpl::read_gpl_text(&text("store_rich.gpl"), "x.gpl").unwrap();
    // The identity line is ignored by the import reader, which gives the same colours and names.
    assert_eq!(read.name, "Workshop");
    assert_eq!(read.entries, rich().entries);
}

#[test]
fn a_gimp_resaved_a_changed_or_a_loose_file_is_damage() {
    let good = text("store_rich.gpl");
    let resaved = good
        .lines()
        .filter(|line| !line.starts_with("# curvyo:"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    let cases = [
        resaved,
        good.replace("Columns: 10", "Columns: 4"),
        good.replace("\n#\n", "\n# a comment\n"),
        good.replace("id=6f1c2a4e", "id=7f1c2a4e"),
        good.replace("rgba=2F6FEE50", "rgba=2F6FEEFF"),
        good.replace("190 210 250", "190 210 251"),
        good.replace("maker=Madeira%20Polyneon", "maker=Madeira%2"),
        good.replace(" code=1147", " colour=1147"),
        good.replace("Name: Workshop", "Name:  Workshop"),
        good.replace("Cardinal Red", &"x".repeat(41)),
        good.replace('\r', "").replace('\n', "\r\n"),
        good.trim_end().to_owned(),
        format!("{good}# curvyo: entry rgba=00000080\n"),
        good.replace(
            "# curvyo: entry rgba=2F6FEE50\n",
            "# curvyo: entry rgba=2F6FEE50\n# curvyo: entry code=1\n",
        ),
        "not a palette".to_owned(),
        String::new(),
    ];
    for bad in cases {
        assert_eq!(
            read_store(&file(), &bad, MAX),
            Err(PaletteReadError::Damaged),
            "{bad}"
        );
    }
    // Another id in the file name than in the text.
    assert_eq!(
        read_store(&format!("{B}.gpl"), &good, MAX),
        Err(PaletteReadError::Damaged)
    );
    // More entries than the limit.
    assert_eq!(
        read_store(&file(), &good, 3),
        Err(PaletteReadError::Damaged)
    );
}

#[test]
fn a_newer_format_is_newer_also_over_the_size_cap() {
    let newer = text("store_newer_v3.gpl");
    assert_eq!(
        read_store(&file(), &newer, MAX),
        Err(PaletteReadError::Newer)
    );
    let mut big = newer.clone();
    while big.len() < 300 * 1024 {
        big.push_str("  0   0   0\tpadding\n");
    }
    assert_eq!(read_store(&file(), &big, MAX), Err(PaletteReadError::Newer));
    // The same size in the current format is damage.
    let damaged = big.replace("format_version=3", "format_version=2");
    assert_eq!(
        read_store(&file(), &damaged, MAX),
        Err(PaletteReadError::Damaged)
    );
}

proptest! {
    #[test]
    fn write_then_read_gives_the_same_palette(
        entries in proptest::collection::vec(
            (any::<[u8; 4]>(), proptest::option::of("[A-Za-z0-9][A-Za-z0-9 ]{0,38}[A-Za-z0-9]"),
             proptest::option::of("[A-Za-z0-9 %=]{1,40}"), proptest::option::of("[A-Za-z0-9]{1,24}")),
            0..=60),
        name in "[A-Za-z0-9][A-Za-z0-9 ]{0,30}[A-Za-z0-9]",
    ) {
        let entries: Vec<PaletteEntry> = entries.into_iter().map(|([r, g, b, a], n, m, c)| PaletteEntry {
            swatch: swatch(r, g, b, a),
            // A name equal to the entry's hex is no name, as the edit stores it.
            name: n.filter(|n| !n.eq_ignore_ascii_case(&format!("{r:02X}{g:02X}{b:02X}"))),
            maker: m.map(|m| m.trim().to_owned()).filter(|m| !m.is_empty()),
            code: c,
        }).collect();
        let rec = record(&name, entries);
        let text = write_store(&rec);
        let read = read_store(&file(), &text, MAX).unwrap();
        prop_assert_eq!(&read, &rec);
        prop_assert_eq!(write_store(&read), text);
    }
}

#[test]
fn format_1_records_become_store_files_with_the_same_content() {
    let legacy = vec![
        (format!("{ID}.json"), text("record_full.json")),
        (
            "0b6c3f1e-2a4d-4b8e-9c7f-1d2e3f4a5b6c.json".to_owned(),
            text("newer_format2.json"),
        ),
        (
            "1a2b3c4d-1111-4222-8333-444455556666.json".to_owned(),
            text("damaged_bad_hex.json"),
        ),
        ("notes.json".to_owned(), text("record_full.json")),
    ];
    let migration = migrate(&legacy, &HashSet::new());
    assert_eq!(migration.unreadable, 2);
    let [LibraryWrite::Write { id, text: gpl }] = &migration.writes[..] else {
        panic!("one store file expected");
    };
    assert_eq!(id, ID);
    golden("migrated_record_full.gpl", gpl);
    let migrated = read_store(&file(), gpl, MAX).unwrap();
    let old = curvyo_ui_core::palette_record::read_palette(
        &format!("{ID}.json"),
        &text("record_full.json"),
    )
    .unwrap();
    assert_eq!(
        migrated, old,
        "name, entries, order, alpha, created and modified"
    );
    assert_eq!(old.entries.len(), V1_MAX_ENTRIES);
    // A store file that exists already is not written again.
    let existing: HashSet<String> = [ID.to_owned()].into_iter().collect();
    assert_eq!(migrate(&legacy, &existing).writes, []);
}

fn library(records: &[PaletteRecord], choice: Option<&str>) -> PaletteLibrary {
    let files: Vec<(String, String)> = records
        .iter()
        .map(|r| (format!("{}.gpl", r.id), write_store(r)))
        .collect();
    PaletteLibrary::load(&files, 0, choice)
}

fn rec_named(id: &str, name: &str, created: u64) -> PaletteRecord {
    PaletteRecord {
        id: id.to_owned(),
        created,
        modified: created,
        name: name.to_owned(),
        entries: vec![plain(1, 2, 3)],
    }
}

#[test]
fn a_fresh_install_has_no_palette_and_nothing_creates_one() {
    let library = PaletteLibrary::default();
    assert_eq!(library.shown(), []);
    assert_eq!(library.active_id(), None);
    assert_eq!(library.unreadable(), 0);
    // The old choice file named "basic": no active palette (criterion 46).
    let old = r#"{"format_version":1,"active":"basic"}"#;
    assert_eq!(library_with_one(Some(old)).active_id(), None);
}

fn library_with_one(choice: Option<&str>) -> PaletteLibrary {
    library(&[rec_named(ID, "Workshop", 1)], choice)
}

#[test]
fn the_active_palette_comes_from_the_choice_file_and_a_delete_picks_the_next() {
    let choice = write_choice(Some(ID));
    let mut lib = library(
        &[rec_named(ID, "One", 1), rec_named(B, "Two", 2)],
        Some(&choice),
    );
    assert_eq!(lib.active_id(), Some(ID));
    let edit = lib.delete(ID).unwrap();
    assert_eq!(lib.active_id(), Some(B), "the next palette in list order");
    assert_eq!(edit.choice, Some(write_choice(Some(B))));
    let edit = lib.delete(B).unwrap();
    assert_eq!(lib.active_id(), None);
    assert_eq!(edit.choice, Some(write_choice(None)));
    // The last one active, deleted: the previous one.
    let mut lib = library(
        &[rec_named(ID, "One", 1), rec_named(B, "Two", 2)],
        Some(&write_choice(Some(B))),
    );
    lib.delete(B).unwrap();
    assert_eq!(lib.active_id(), Some(ID));
}

#[test]
fn new_palette_is_the_first_action_and_names_count_up() {
    let mut lib = PaletteLibrary::default();
    lib.new_palette(ID, 1).unwrap();
    assert_eq!(lib.palette(ID).unwrap().name, "Palette 1");
    lib.new_palette(B, 2).unwrap();
    assert_eq!(lib.palette(B).unwrap().name, "Palette 2");
    assert_eq!(lib.rename(ID, "palette 2", 3), Ok(Err(NameRefusal::Taken)));
    // The most are 100 palettes (criterion 49).
    for n in 3..=100u32 {
        lib.new_palette(&format!("00000000-0000-4000-8000-{n:012}"), u64::from(n))
            .unwrap();
    }
    assert_eq!(lib.new_palette(C, 101), Err(PaletteRefusal::Cap));
    assert_eq!(lib.copy_palette(ID, C, 101), Err(PaletteRefusal::Cap));
}

#[test]
fn files_that_are_no_store_files_are_ignored_and_unreadable_ones_counted() {
    let good = write_store(&rec_named(ID, "One", 1));
    let files = vec![
        (file(), good.clone()),
        (format!("{B}.gpl"), text("store_newer_v3.gpl")),
        (
            "1a2b3c4d-1111-4222-8333-444455556666.gpl".to_owned(),
            "GIMP Palette\n".to_owned(),
        ),
        ("notes.gpl".to_owned(), good.clone()),
        (format!("{ID}.json"), good),
    ];
    let lib = PaletteLibrary::load(&files, 1, None);
    assert_eq!(
        lib.unreadable(),
        3,
        "two store files and one from the migration"
    );
    assert_eq!(lib.shown().len(), 1);
}

#[test]
fn entries_are_equal_in_rgba_maker_and_code_and_names_are_set_and_cleared() {
    let mut lib = PaletteLibrary::default();
    lib.new_palette(ID, 1).unwrap();
    let thread = |code: &str| PaletteEntry {
        maker: Some("Madeira".to_owned()),
        code: Some(code.to_owned()),
        ..plain(9, 9, 9)
    };
    lib.add_entry(ID, plain(9, 9, 9), 2).unwrap();
    // The same sRGB colour as a thread is another entry, and two threads of one colour are two.
    lib.add_entry(ID, thread("1"), 3).unwrap();
    lib.add_entry(ID, thread("2"), 4).unwrap();
    assert_eq!(
        lib.add_entry(ID, thread("2"), 5),
        Err(PaletteRefusal::Duplicate)
    );
    assert_eq!(
        lib.add_entry(ID, plain(9, 9, 9), 5),
        Err(PaletteRefusal::Duplicate)
    );
    // Names: set, trimmed, cut at 40, a hex name is none, an empty one clears.
    lib.set_entry_name(ID, 0, Some("  Red 700  "), 6).unwrap();
    assert_eq!(
        lib.palette(ID).unwrap().entries[0].name.as_deref(),
        Some("Red 700")
    );
    lib.set_entry_name(ID, 0, Some(&"x".repeat(60)), 7).unwrap();
    assert_eq!(
        lib.palette(ID).unwrap().entries[0]
            .name
            .as_ref()
            .map(String::len),
        Some(40)
    );
    lib.set_entry_name(ID, 0, Some("090909"), 8).unwrap();
    assert_eq!(lib.palette(ID).unwrap().entries[0].name, None);
    lib.set_entry_name(ID, 1, Some("Thread"), 9).unwrap();
    lib.set_entry_name(ID, 1, Some("   "), 10).unwrap();
    assert_eq!(lib.palette(ID).unwrap().entries[1].name, None);
    assert_eq!(
        lib.set_entry_name(ID, 9, Some("x"), 11),
        Err(PaletteRefusal::NoEntry)
    );
}
