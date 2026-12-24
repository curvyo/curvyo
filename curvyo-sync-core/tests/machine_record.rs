//! `specs/yccg-cloud` plan D2c.1 (criterion 67 d; adrs.md §d.7 A1): the machine record v1 an
//! enrolling app seals into the machine room, against its golden file; a record of another
//! version, a cut one and one with bytes after its end are refused.
#![allow(clippy::unwrap_used)]

mod support;

use curvyo_crypto_core::DocumentId;
use curvyo_sync_core::machine_record::{MachineRecord, MachineRecordError};
use support::device;

const GOLDEN: &[u8] = include_bytes!("fixtures/machine_record_v1.bin");

fn record() -> MachineRecord {
    MachineRecord {
        name: "Laser PC".into(),
        connector: device(2).identity(),
        lan_spki_sha256: Some([0x5a; 32]),
        workspaces: vec![DocumentId([0x0b; 16])],
    }
}

#[test]
fn the_machine_record_v1_matches_its_golden_and_reads_back() {
    let bytes = record().encode().unwrap();
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write("tests/fixtures/machine_record_v1.bin", &bytes).unwrap();
    }
    assert_eq!(bytes, GOLDEN);
    assert_eq!(MachineRecord::decode(GOLDEN).unwrap(), record());
    let without = MachineRecord {
        lan_spki_sha256: None,
        workspaces: Vec::new(),
        ..record()
    };
    assert_eq!(
        MachineRecord::decode(&without.encode().unwrap()).unwrap(),
        without
    );
}

#[test]
fn another_version_a_cut_record_and_trailing_bytes_are_refused() {
    let mut other = GOLDEN.to_vec();
    other[3] = 2;
    assert_eq!(
        MachineRecord::decode(&other),
        Err(MachineRecordError::Malformed)
    );
    assert!(MachineRecord::decode(&GOLDEN[..GOLDEN.len() - 1]).is_err());
    let mut longer = GOLDEN.to_vec();
    longer.push(0);
    assert!(MachineRecord::decode(&longer).is_err());
    let unnamed = MachineRecord {
        name: String::new(),
        ..record()
    };
    assert!(unnamed.encode().is_err());
}
