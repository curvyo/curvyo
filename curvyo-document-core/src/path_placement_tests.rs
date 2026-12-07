//! Tests of [`super`]: the lazy format bump before a placement write.
#![allow(clippy::unwrap_used)]
use super::*;
use crate::{AnchorId, NewAnchor, Point, Vec2};

#[test]
fn legacy_format_is_migrated_before_translation_and_survives_undo() {
    let doc = Document::new(410);
    let path = doc
        .create_editable_curve(
            &[
                NewAnchor::corner(AnchorId::new(410, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(410, 2), Point::new(1.0, 0.0)),
            ],
            false,
            CurveKind::Spiro,
        )
        .unwrap();
    let root = doc.loro().get_map(crate::document::ROOT_MAP);
    root.insert(
        crate::document::KEY_FORMAT_VERSION,
        crate::CURRENT_FORMAT_VERSION - 1,
    )
    .unwrap();
    doc.commit_migration(|_| {});
    doc.translate_objects(&[path], Vec2::new(4.0, 5.0)).unwrap();
    assert_eq!(
        root.get(crate::document::KEY_FORMAT_VERSION)
            .unwrap()
            .get_deep_value(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
    let step = doc.own_steps().last().unwrap().step;
    doc.undo_step(step).unwrap();
    assert_eq!(
        root.get(crate::document::KEY_FORMAT_VERSION)
            .unwrap()
            .get_deep_value(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
    assert_eq!(doc.path(path).unwrap().spiro_transform, None);
}
#[test]
fn unlink_of_legacy_spiro_clone_migrates_before_writing_placement() {
    let doc = Document::new(411);
    let path = doc
        .create_editable_curve(
            &[
                NewAnchor::corner(AnchorId::new(411, 1), Point::new(0.0, 0.0)),
                NewAnchor::corner(AnchorId::new(411, 2), Point::new(1.0, 0.0)),
            ],
            false,
            CurveKind::Spiro,
        )
        .unwrap();
    let clone = doc.linked_clone(&[path], &[]).unwrap()[0];
    let root = doc.loro().get_map(crate::document::ROOT_MAP);
    root.insert(
        crate::document::KEY_FORMAT_VERSION,
        crate::CURRENT_FORMAT_VERSION - 1,
    )
    .unwrap();
    doc.commit_migration(|_| {});
    doc.unlink_clones(&[crate::CopySource {
        id: clone,
        anchor_ids: vec![AnchorId::new(411, 3), AnchorId::new(411, 4)],
    }])
    .unwrap();
    assert_eq!(
        root.get(crate::document::KEY_FORMAT_VERSION)
            .unwrap()
            .get_deep_value(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
    assert!(doc.path(clone).unwrap().spiro_transform.is_some());
    let step = doc.own_steps().last().unwrap().step;
    doc.undo_step(step).unwrap();
    assert_eq!(
        root.get(crate::document::KEY_FORMAT_VERSION)
            .unwrap()
            .get_deep_value(),
        LoroValue::I64(i64::from(crate::CURRENT_FORMAT_VERSION))
    );
}
