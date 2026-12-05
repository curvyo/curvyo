//! The outputs of a QR series (`specs/0170-qr-studio` slice 5, criteria 66 and 69, ADR 0111 decisions 10 and 12):
//! Convert to paths gives one compound path per code in row order, and refuses while a row has an error, with
//! the Codes extension off and above the 32 MB cap.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_codes_core::batch::Source;
use curvyo_document_core::{Document, NodeId, ObjectSnapshot, Point};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::AnchorIdMinter;
use curvyo_ui_core::series::{self, ConvertRefusal, SeriesEdit};
use curvyo_ui_core::{ExtensionSettings, instance};

const QR: &str = "curvyo.codes/qr";

fn series_of(template: &str, edits: &[SeriesEdit]) -> (Document, ExtensionSettings, NodeId) {
    let document = Document::new(1);
    let extensions = ExtensionSettings::default();
    let id = instance::place(&document, &extensions, QR, Point::new(50.0, 40.0)).unwrap();
    for (key, value) in [
        ("content_type", ParamValue::Choice("text".into())),
        ("text_text", ParamValue::Text(template.into())),
    ] {
        instance::change_value(&document, &extensions, id, key, &value).unwrap();
    }
    series::apply(
        &document,
        &extensions,
        id,
        &SeriesEdit::Source(Source::Counter),
    )
    .unwrap();
    for edit in edits {
        series::apply(&document, &extensions, id, edit).unwrap();
    }
    (document, extensions, id)
}

fn convert(
    document: &Document,
    extensions: &ExtensionSettings,
    id: NodeId,
) -> Result<(), ConvertRefusal> {
    let mut minter = AnchorIdMinter::new(7);
    document.batch("convert_series", |d| {
        series::convert_series(d, extensions, &mut minter, id)
    })
}

#[test]
fn convert_gives_one_compound_path_per_code_in_row_order_in_one_group() {
    let (document, extensions, id) = series_of(
        "N{serial}",
        &[SeriesEdit::CounterEnd(6), SeriesEdit::Columns(3)],
    );
    convert(&document, &extensions, id).unwrap();
    assert!(document.generated(id).is_none() && document.generated_series(id).is_none());
    let leaves = document.leaves_of(id);
    assert_eq!(leaves.len(), 6, "one path per code");
    let corner = |leaf: NodeId| {
        let ObjectSnapshot::Path(path) = document.object(leaf).unwrap() else {
            panic!("a path")
        };
        let first = path.all_anchors().next().unwrap().point;
        (first.x, first.y)
    };
    let corners: Vec<(f64, f64)> = leaves.iter().map(|leaf| corner(*leaf)).collect();
    // Row by row: three across, then the next row down.
    assert!(corners[1].0 > corners[0].0 && (corners[1].1 - corners[0].1).abs() < 3.0);
    assert!(corners[3].1 > corners[0].1 && (corners[3].0 - corners[0].0).abs() < 3.0);
    assert!(corners[5].0 > corners[3].0);
}

#[test]
fn a_row_with_an_error_refuses_every_output_and_names_the_rows() {
    let document = Document::new(1);
    let extensions = ExtensionSettings::default();
    let id = instance::place(&document, &extensions, QR, Point::new(0.0, 0.0)).unwrap();
    for (key, value) in [
        ("content_type", ParamValue::Choice("text".into())),
        ("text_text", ParamValue::Text("{product}".into())),
    ] {
        instance::change_value(&document, &extensions, id, key, &value).unwrap();
    }
    series::apply(
        &document,
        &extensions,
        id,
        &SeriesEdit::Source(Source::Table),
    )
    .unwrap();
    series::apply(
        &document,
        &extensions,
        id,
        &SeriesEdit::LoadTable {
            name: "t.csv".into(),
            bytes: b"product;n\nLamp;1\n;2\nDesk;3\n;4\n".to_vec(),
            reload: false,
        },
    )
    .unwrap();
    let snapshot = document.generated(id).unwrap();
    let view = series::SeriesView::build(
        &snapshot,
        series::table_bytes(&document, &series::settings_of(&snapshot)).as_deref(),
    );
    assert_eq!((view.check.rows, view.check.ok), (4, 2));
    assert_eq!(view.check.error_rows, [2, 4]);
    let text = view.refusal().unwrap();
    assert_eq!(text, "2 rows cannot be encoded: 2, 4. Fix or remove them.");
    assert_eq!(
        convert(&document, &extensions, id),
        Err(ConvertRefusal::Text(text))
    );
    assert!(document.generated(id).is_some(), "nothing was converted");
    assert_eq!(
        series::blocked_rows_text(&[7]).as_deref(),
        Some("1 row cannot be encoded: 7. Fix or remove them.")
    );
    let many: Vec<u32> = (1..=22).collect();
    assert!(
        series::blocked_rows_text(&many)
            .unwrap()
            .contains("1, 2, 3, 4, 5, 6, 7, 8, 9, 10 and 12 more")
    );
}

#[test]
fn the_codes_extension_off_refuses_every_output() {
    let (document, extensions, id) = series_of("{serial}", &[SeriesEdit::CounterEnd(3)]);
    let mut off = extensions.clone();
    off.set_enabled("curvyo.codes", false);
    let snapshot = document.generated(id).unwrap();
    let view = series::SeriesView::build(&snapshot, None);
    assert_eq!(
        series::output_refusal(&snapshot, &off, &view).as_deref(),
        Some("This QR series needs the Codes extension")
    );
    assert!(series::output_refusal(&snapshot, &extensions, &view).is_none());
    assert_eq!(
        convert(&document, &off, id),
        Err(ConvertRefusal::Text(
            "This QR series needs the Codes extension".into()
        ))
    );
}

#[test]
fn convert_is_capped_at_32_mb_and_names_how_many_codes_fit() {
    let long = "x".repeat(1200);
    let (document, extensions, id) = series_of(
        &long,
        &[SeriesEdit::CounterEnd(2_000), SeriesEdit::Columns(40)],
    );
    let snapshot = document.generated(id).unwrap();
    let view = series::SeriesView::build(&snapshot, None);
    let (bytes, per_code) = series::convert_estimate(&view, &snapshot);
    assert!(bytes > series::CONVERT_CAP_BYTES, "{bytes}");
    let Err(ConvertRefusal::Text(text)) = convert(&document, &extensions, id) else {
        panic!("refused")
    };
    assert!(
        text.starts_with("Too large to convert: 2,000 codes need about "),
        "{text}"
    );
    assert!(text.ends_with(" fit in 32 MB."), "{text}");
    assert_eq!(text, series::too_large_text(2_000, bytes, per_code));
    assert!(document.generated(id).is_some(), "refused before any work");
    assert_eq!(
        series::too_large_text(4_000, 46_000_000, 11_500),
        "Too large to convert: 4,000 codes need about 46 MB; 2,917 fit in 32 MB."
    );
}
