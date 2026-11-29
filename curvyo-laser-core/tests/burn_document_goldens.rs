//! The laser extension reads the format 71 goldens of `curvyo-document-core/tests/fixtures/`
//! (`specs/0166-stroke-burn` criteria 4, 5, 6, 20; `adrs.md` B2, B3): every operation Burns and
//! own value, and every damage.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use curvyo_document_core::{Document, ItemRecord, OperationSnapshot, unpack};
use curvyo_laser_core::operations::{KindRead, OperationKind};
use curvyo_laser_core::settings::{Burn, OptionsDamage, read_options, read_own_burn};
use curvyo_laser_core::tabs::RecordDamage;

fn golden(name: &str) -> Document {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../curvyo-document-core/tests/fixtures")
        .join(name);
    unpack(5, &std::fs::read(path).unwrap()).unwrap()
}

fn operations(d: &Document) -> Vec<OperationSnapshot> {
    d.operations(d.manufacturings()[0].id).unwrap()
}

fn kind(op: &OperationSnapshot) -> OperationKind {
    KindRead::of(op.kind.as_deref()).known().unwrap()
}

#[test]
fn the_golden_reads_every_operation_burn_and_own_value() {
    let d = golden("laser_burn_v71.curvyo");
    let ops = operations(&d);
    let by_name = |name: &str| ops.iter().find(|o| o.name == name).unwrap();
    let burn = |op: &OperationSnapshot| read_options(op.options.as_ref(), kind(op)).unwrap().burn;
    assert_eq!(burn(by_name("Cut 1")), Some(Burn::Stroke));
    assert_eq!(burn(by_name("Score 1")), Some(Burn::Both));
    assert_eq!(burn(by_name("Cut-out 1")), None, "unset");
    let own = |name: &str| {
        let records = d
            .operation_records(by_name(name).id, ItemRecord::Burn)
            .unwrap();
        read_own_burn(records.values().next().unwrap())
    };
    assert_eq!(own("Cut 1"), Ok(Burn::Path));
    assert_eq!(own("Cut-out 1"), Ok(Burn::Stroke));
}

#[test]
fn every_damaged_burn_reads_as_damage() {
    let d = golden("laser_burn_damaged_v71.curvyo");
    let ops = operations(&d);
    let by_name = |name: &str| ops.iter().find(|o| o.name == name).unwrap();
    let read = |name: &str| {
        let op = by_name(name);
        read_options(op.options.as_ref(), kind(op))
    };
    assert_eq!(read("Damaged 1"), Err(OptionsDamage::BadValue));
    assert_eq!(read("Damaged 2"), Err(OptionsDamage::WrongType));
    assert_eq!(read("Damaged 3"), Err(OptionsDamage::KeyOnKind), "Image");
    let records = d
        .operation_records(by_name("Damaged own").id, ItemRecord::Burn)
        .unwrap();
    assert_eq!(
        read_own_burn(records.values().next().unwrap()),
        Err(RecordDamage::BadValue)
    );
}
