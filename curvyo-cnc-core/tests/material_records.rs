//! The CNC material record goldens of `specs/hhhm-cnc-materials` criterion 2 (`adrs.md` MR10,
//! `tests/fixtures/materials/`): a record with ranges and a note reads and writes byte for byte,
//! one damaged case per reason, a newer one and another family's skipped. `CURVYO_UPDATE_GOLDEN=1`
//! rewrites the readable goldens.

#![allow(clippy::unwrap_used, clippy::missing_panics_doc, missing_docs)]

use curvyo_cnc_core::{
    CncMaterial, MATERIAL_FORMAT_VERSION, MaterialError, merge_cnc_material_record,
    read_cnc_material_record, write_cnc_material_record,
};
use curvyo_library_core::{MergeReason, RecordMerge, record_file_name};

#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const ID: &str = "7a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b";
const MODIFIED: i64 = 1_765_000_000_000;

/// "Test MDF": a test material, not advice, with a note.
fn material() -> CncMaterial {
    let mut m = CncMaterial::new(ID, "Test MDF", MODIFIED);
    m = m
        .edit("cutting", "250:500")
        .unwrap()
        .edit("fz", "0.05:0.6")
        .unwrap();
    m.edit("note", "best with a vacuum").unwrap()
}

fn path(name: &str) -> String {
    format!(
        "{}/tests/fixtures/materials/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn golden(name: &str, text: &str) {
    if std::env::var_os("CURVYO_UPDATE_GOLDEN").is_some() {
        std::fs::write(path(name), text).unwrap();
    }
    assert_eq!(text, std::fs::read_to_string(path(name)).unwrap(), "{name}");
}

#[test]
fn c2_a_record_with_ranges_and_a_note_writes_byte_for_byte_and_reads_back() {
    let text = write_cnc_material_record(&material());
    golden("cnc_material.json", &text);
    assert_eq!(
        read_cnc_material_record(&record_file_name(ID), &text),
        Ok(material())
    );
    assert!(text.contains(&format!("\"format_version\": {MATERIAL_FORMAT_VERSION}")));
    assert_eq!(MATERIAL_FORMAT_VERSION, 8);
    // An empty note is written, the record is canonical: read, write, read is the identity.
    let empty = CncMaterial::new(ID, "Empty", MODIFIED);
    let text = write_cnc_material_record(&empty);
    assert!(text.contains("\"note\": \"\""), "{text}");
    let read = read_cnc_material_record(&record_file_name(ID), &text).unwrap();
    assert_eq!(write_cnc_material_record(&read), text);
}

/// One damaged fixture per reason (MR10), each listed with its reason and never rewritten.
#[test]
fn c2_each_damage_reason_is_listed_with_its_reason_and_nothing_is_rewritten() {
    let file = record_file_name(ID);
    let text = write_cnc_material_record(&material());
    let cases = [
        (
            "damaged_range.json",
            "    250,\n    500\n",
            "    250,\n    2001\n",
            "A cutting speed is out of its range.",
        ),
        (
            "damaged_min_above_max.json",
            "    250,\n    500\n",
            "    600,\n    500\n",
            "A minimum is above its maximum.",
        ),
        (
            "damaged_fz_micrometre.json",
            "    0.05,\n    0.6\n",
            "    0.0505,\n    0.6\n",
            "A feed per tooth is out of its range or not a whole micrometre.",
        ),
        (
            "damaged_note.json",
            "\"best with a vacuum\"",
            &format!("\"{}\"", "n".repeat(201)),
            "The note is over 200 characters.",
        ),
        (
            "damaged_rows.json",
            "\"note\": \"best with a vacuum\"",
            "\"rows\": {}",
            "A value is missing, unknown or of the wrong type.",
        ),
    ];
    for (name, from, to, reason) in cases {
        assert!(text.contains(from), "{from}");
        let bad = text.replacen(from, to, 1);
        golden(name, &bad);
        assert_eq!(
            read_cnc_material_record(&file, &bad),
            Err(MaterialError::Damaged(reason.to_owned())),
            "{name}"
        );
    }
    for (from, to, reason) in [
        (
            "\"name\": \"Test MDF\"",
            "\"name\": \"\"",
            "Name is 1 to 40 characters.",
        ),
        (
            "\"name\": \"Test MDF\"",
            "\"name\": \"A name that is much longer than forty characters\"",
            "Name is 1 to 40 characters.",
        ),
        (
            "\"modified\"",
            "\"changed\"",
            "A value is missing, unknown or of the wrong type.",
        ),
    ] {
        let bad = text.replacen(from, to, 1);
        assert_eq!(
            read_cnc_material_record(&file, &bad),
            Err(MaterialError::Damaged(reason.to_owned())),
            "{to}"
        );
    }
    assert_eq!(
        read_cnc_material_record(
            &record_file_name("8a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b"),
            &text
        ),
        Err(MaterialError::Damaged(
            "The id differs from the file name.".to_owned()
        ))
    );
    let huge = format!(
        "{{\"format_version\": 8, \"kind\": \"cnc\", \"pad\": \"{}\"}}",
        "x".repeat(70_000)
    );
    assert_eq!(
        read_cnc_material_record(&file, &huge),
        Err(MaterialError::Damaged(
            "The file is over 64 KiB.".to_owned()
        ))
    );
}

#[test]
fn c2_a_newer_record_is_newer_and_another_familys_record_is_skipped_silently() {
    let file = record_file_name(ID);
    let text = write_cnc_material_record(&material());
    let newer = text.replacen("\"format_version\": 8", "\"format_version\": 9", 1);
    assert_eq!(
        read_cnc_material_record(&file, &newer),
        Err(MaterialError::Newer)
    );
    for kind in ["cutter", "laser", "embroidery", "other"] {
        let foreign = text.replacen("\"kind\": \"cnc\"", &format!("\"kind\": \"{kind}\""), 1);
        assert_eq!(
            read_cnc_material_record(&file, &foreign),
            Err(MaterialError::OtherFamily),
            "{kind}"
        );
    }
    assert_eq!(
        read_cnc_material_record(&file, "not json"),
        Err(MaterialError::OtherFamily)
    );
}

#[test]
fn c2_the_merge_keeps_the_newer_record_and_never_takes_a_damaged_one() {
    let local = write_cnc_material_record(&material());
    let mut later = material();
    later.modified += 1;
    assert!(matches!(
        merge_cnc_material_record(ID, &write_cnc_material_record(&later), Some(&local)),
        RecordMerge::IncomingWins { .. }
    ));
    let bad = local.replacen("    250,\n    500\n", "    600,\n    500\n", 1);
    assert_eq!(
        merge_cnc_material_record(ID, &bad, Some(&local)),
        RecordMerge::SkipIncoming {
            reason: MergeReason::Damaged
        }
    );
}
