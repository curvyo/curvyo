//! The golden `devices_list_machine_heads.bin` (`specs/yccg-cloud` adrs.md §d.7 A1 note "carried
//! heads"): a format 1 devices list with the map `machine_heads`: two slots of one room, one of
//! another room, one element that is not 64 hex, a slot without a list. Regenerate with
//! `UPDATE_YCCG_D_FIXTURES=1`. The older `devices_list_machines.bin` must still read.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_document_core::{DEVICES_LIST_FORMAT_VERSION, DevicesList};
use loro::{LoroDoc, LoroValue};

const ROOM: [u8; 16] = [0xc1; 16];
const OTHER: [u8; 16] = [0xc2; 16];
const A: [u8; 32] = [0xa1; 32];
const B: [u8; 32] = [0xb2; 32];

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, b| {
        write!(out, "{b:02x}").unwrap();
        out
    })
}

/// Writes a slot by hand, as an odd writer could: `heads` as given, any text.
fn raw_slot(doc: &LoroDoc, key: &str, heads: &[&str]) {
    let list: Vec<LoroValue> = heads.iter().map(|h| LoroValue::from(*h)).collect();
    let value = std::collections::HashMap::from([("heads".to_owned(), LoroValue::from(list))]);
    doc.get_map("machine_heads")
        .insert(key, LoroValue::from(value))
        .unwrap();
}

#[test]
fn golden_devices_list_machine_heads_reads_the_union_and_drops_odd_elements() {
    let path = fixture("devices_list_machine_heads.bin");
    if std::env::var_os("UPDATE_YCCG_D_FIXTURES").is_some() {
        let list = DevicesList::new(1);
        list.set_machine(ROOM, "Laser PC", Some([0x9e; 32]), &[])
            .unwrap();
        list.set_machine_heads(ROOM, A, &[[0x30; 32], [0x10; 32]])
            .unwrap();
        list.set_machine_heads(OTHER, A, &[[0x77; 32]]).unwrap();
        let doc = LoroDoc::new();
        doc.set_peer_id(1).unwrap();
        doc.import(&list.snapshot().unwrap()).unwrap();
        // Slot of B: one head shared with A, one new, one that is not 64 hex.
        raw_slot(
            &doc,
            &format!("{}:{}", hex(&ROOM), hex(&B)),
            &[&hex(&[0x20; 32]), &hex(&[0x30; 32]), "not-hex"],
        );
        // A slot without a list, and one whose member is not 64 hex.
        doc.get_map("machine_heads")
            .insert(&format!("{}:{}", hex(&ROOM), hex(&[0xc3; 32])), "text")
            .unwrap();
        raw_slot(&doc, &format!("{}:zz", hex(&ROOM)), &[&hex(&[0x99; 32])]);
        doc.commit();
        std::fs::write(&path, doc.export(loro::ExportMode::Snapshot).unwrap()).unwrap();
    }
    let list = DevicesList::from_snapshot(5, &std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(DEVICES_LIST_FORMAT_VERSION, 1);
    assert_eq!(
        list.machine_heads(&ROOM),
        vec![[0x10; 32], [0x20; 32], [0x30; 32]],
        "the union of both slots, ascending, the bad element and the odd slots dropped"
    );
    assert_eq!(list.machine_heads(&OTHER), vec![[0x77; 32]]);
    assert_eq!(list.machine_heads(&[0xc9; 16]), Vec::<[u8; 32]>::new());
    assert_eq!(list.machines()[0].label, "Laser PC");
}

#[test]
fn the_older_golden_without_machine_heads_still_reads() {
    let bytes = std::fs::read(fixture("devices_list_machines.bin")).unwrap();
    let list = DevicesList::from_snapshot(5, &bytes).unwrap();
    assert_eq!(list.machines().len(), 2);
    assert_eq!(list.machine_heads(&[0xc1; 16]), Vec::<[u8; 32]>::new());
}
