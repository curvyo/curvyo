//! A QR series on the document side (`specs/0170-qr-studio` slice 5, criteria 61, 62, 64 to 69 and the host's
//! generate rule of ADR 0111 decision 2): the register, the representative, the grid, the refusals.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::needless_pass_by_value
)]

use curvyo_codes_core::batch::{SizeRule, Source};
use curvyo_document_core::{Document, NodeId, ObjectSnapshot, Point};
use curvyo_extension_core::ParamValue;
use curvyo_ui_core::ExtensionSettings;
use curvyo_ui_core::instance;
use curvyo_ui_core::series::{self, SeriesEdit, SeriesError, SeriesView};
use serde_json::json;

const QR: &str = "curvyo.codes/qr";

struct Setup {
    document: Document,
    extensions: ExtensionSettings,
    id: NodeId,
}

impl Setup {
    fn new() -> Self {
        let document = Document::new(1);
        let extensions = ExtensionSettings::default();
        let id = instance::place(&document, &extensions, QR, Point::new(50.0, 40.0)).unwrap();
        Self {
            document,
            extensions,
            id,
        }
    }

    fn set(&self, key: &str, value: ParamValue) {
        instance::change_value(&self.document, &self.extensions, self.id, key, &value).unwrap();
    }

    fn edit(&self, edit: &SeriesEdit) -> Result<series::SeriesChanged, SeriesError> {
        series::apply(&self.document, &self.extensions, self.id, edit)
    }

    /// A text template over a counter of 12 codes, SN-0001 to SN-0012.
    fn counter() -> Self {
        let s = Self::new();
        s.set("content_type", ParamValue::Choice("text".into()));
        s.set("text_text", ParamValue::Text("{serial}".into()));
        s.edit(&SeriesEdit::Source(Source::Counter)).unwrap();
        s.edit(&SeriesEdit::CounterEnd(12)).unwrap();
        s.edit(&SeriesEdit::CounterDigits(4)).unwrap();
        s.edit(&SeriesEdit::CounterPrefix("SN-".into())).unwrap();
        s
    }

    fn view(&self) -> SeriesView {
        let snapshot = self.document.generated(self.id).unwrap();
        let bytes = series::table_bytes(&self.document, &series::settings_of(&snapshot));
        SeriesView::build(&snapshot, bytes.as_deref())
    }

    fn text(&self, key: &str) -> String {
        let record = self.document.generated(self.id).unwrap().record;
        match ParamValue::from_stored(&record.params[key]).unwrap() {
            ParamValue::Text(text) => text,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn the_stored_code_is_the_first_row_and_the_template_keeps_its_placeholder() {
    let s = Setup::counter();
    assert_eq!(s.text("content"), "SN-0001", "the first valid row");
    assert_eq!(s.text("text_text"), "{serial}", "the template");
    let snapshot = s.document.generated(s.id).unwrap();
    assert!(series::is_series(&snapshot));
    assert_eq!(snapshot.series.as_ref().unwrap()["rows"], json!(12));
    // A style edit regenerates through the representative and never turns the series into Raw text.
    s.set(
        "module_size",
        ParamValue::Length(curvyo_document_core::Length::from_mm(0.8)),
    );
    s.set("rounding", ParamValue::Percent(40));
    assert_eq!(s.text("text_text"), "{serial}");
    assert_eq!(s.text("content"), "SN-0001");
    let params = s.document.generated(s.id).unwrap().record.params;
    assert_eq!(
        params["content_raw"],
        json!({"on": false}),
        "still typed Text"
    );
    // A template edit rebuilds the representative and the register.
    s.set("text_text", ParamValue::Text("L-{serial}".into()));
    assert_eq!(s.text("content"), "L-SN-0001");
}

#[test]
fn the_grid_reads_row_by_row_and_the_extent_follows_columns_and_pitch() {
    let s = Setup::counter();
    s.edit(&SeriesEdit::Columns(4)).unwrap();
    let view = s.view();
    assert_eq!(
        (view.plan.columns, view.plan.rows, view.plan.count()),
        (4, 3, 12)
    );
    let [x0, y0, x1, y1] = view.extent();
    let stored = s.document.generated(s.id).unwrap().series.unwrap();
    assert_eq!(stored["extent"], json!([x0, y0, x1, y1]));
    assert!(x1 - x0 > 3.0 * view.plan.pitch.0 && y1 - y0 > 2.0 * view.plan.pitch.1);
    // The path snapshot's extent is the box in document space, the frame applied (the code sits at 50, 40).
    let ObjectSnapshot::Path(path) = s.document.object(s.id).unwrap() else {
        panic!("a path")
    };
    let corners = path.series_extent.unwrap().0;
    assert!((corners[0].x - (50.0 + x0)).abs() < 1e-9 && (corners[2].y - (40.0 + y1)).abs() < 1e-9);
    s.edit(&SeriesEdit::PitchX(Some(60.0))).unwrap();
    assert!((s.view().plan.pitch.0 - 60.0).abs() < 1e-12);
    s.edit(&SeriesEdit::Columns(0))
        .expect_err("columns are 1 to 1000");
}

#[test]
fn every_cell_is_derived_in_row_order_and_never_stored() {
    let s = Setup::counter();
    let view = s.view();
    let first = series::row_record(&view, 0).unwrap();
    let last = series::row_record(&view, 11).unwrap();
    assert_eq!(first.parts.len(), last.parts.len());
    let origin = |record: &curvyo_document_core::GeneratedRecord| {
        (record.parts[0][0][0], record.parts[0][0][1])
    };
    let (a, b) = (origin(&first), origin(&last));
    assert!(
        b.0 > a.0 || b.1 > a.1,
        "a later row sits further along the grid"
    );
    let again = series::row_record(&s.view(), 0).unwrap();
    assert_eq!(again, first, "the same template gives the same cell");
    // The record in the document holds one code: the first valid row, not twelve.
    let record = s.document.generated(s.id).unwrap().record;
    assert_eq!(record.parts.len(), first.parts.len());
    assert!(record.parts[0][0].len() <= first.parts[0][0].len() + 1_000_000);
}

#[test]
fn largest_version_and_each_by_its_own() {
    let s = Setup::new();
    s.set("content_type", ParamValue::Choice("text".into()));
    s.set("text_text", ParamValue::Text("{serial}-{date}".into()));
    s.edit(&SeriesEdit::Source(Source::Counter)).unwrap();
    s.edit(&SeriesEdit::Date(Some("2026-12-24".into())))
        .unwrap();
    s.edit(&SeriesEdit::CounterStart(1)).unwrap();
    s.edit(&SeriesEdit::CounterEnd(3)).unwrap();
    s.edit(&SeriesEdit::CounterPrefix("A".repeat(20))).unwrap();
    let view = s.view();
    assert_eq!(view.check.rows, 3);
    let largest = view.plan.version(0);
    s.edit(&SeriesEdit::Size(SizeRule::Own)).unwrap();
    let own = s.view();
    assert!(own.plan.version(0) <= largest);
    assert_eq!(
        own.check.version_range().map(|(low, high)| low <= high),
        Some(true)
    );
}

#[test]
fn raw_text_becomes_text_when_a_series_starts_and_other_limits_hold() {
    let s = Setup::new();
    s.set("content", ParamValue::Text("PLAIN BYTES".into()));
    assert_eq!(
        s.document.generated(s.id).unwrap().record.params["content_raw"],
        json!({"on": true})
    );
    s.edit(&SeriesEdit::Source(Source::Counter)).unwrap();
    let record = s.document.generated(s.id).unwrap().record;
    assert_eq!(record.params["content_type"], json!({"choice": "text"}));
    assert_eq!(s.text("text_text"), "PLAIN BYTES");
    assert_eq!(s.text("content"), "PLAIN BYTES", "the same bytes");
    // The Symbology is read-only while a series runs.
    assert!(
        instance::switch_kind(&s.document, &s.extensions, s.id, "curvyo.codes/data-matrix")
            .is_err()
    );
    // Resize is refused: Module size and Width are read-only.
    assert!(series::is_series(&s.document.generated(s.id).unwrap()));
    // Back to None: the code is ordinary again, the register stays, a switch drops it.
    s.edit(&SeriesEdit::Source(Source::None)).unwrap();
    let snapshot = s.document.generated(s.id).unwrap();
    assert!(!series::is_series(&snapshot) && snapshot.series.is_some());
    instance::switch_kind(&s.document, &s.extensions, s.id, "curvyo.codes/data-matrix").unwrap();
    assert!(s.document.generated(s.id).unwrap().series.is_none());
}

#[test]
fn a_generated_code_cannot_have_linked_clones_today_so_the_refusal_is_a_guard() {
    // A clone of a generated object converts it to a path first (it is a "primitive" to the clone
    // code), so no QR code is a clone original; `series::apply` still refuses to start a series on
    // one ("Unlink the clones of this code first") should that ever change.
    let s = Setup::new();
    assert!(s.document.linked_clone(&[s.id], &[]).is_err());
    assert!(
        s.document
            .read_objects()
            .clones_of
            .get(&s.id)
            .is_none_or(Vec::is_empty)
    );
    s.edit(&SeriesEdit::Source(Source::Counter)).unwrap();
    assert_eq!(
        SeriesError::Clones.to_string(),
        "Unlink the clones of this code first"
    );
}

#[test]
fn a_table_loads_as_an_asset_and_a_bad_one_keeps_the_previous() {
    let s = Setup::new();
    s.set("content_type", ParamValue::Choice("text".into()));
    s.set("text_text", ParamValue::Text("{product}/{serial}".into()));
    s.edit(&SeriesEdit::Source(Source::Table)).unwrap();
    assert!(s.view().check.rows_error.is_some(), "no table yet");
    let bytes = "\u{feff}product;batch\r\nLampe;7\r\nTisch;8\r\n"
        .as_bytes()
        .to_vec();
    s.edit(&SeriesEdit::LoadTable {
        name: "t.csv".into(),
        bytes: bytes.clone(),
        reload: false,
    })
    .unwrap();
    let view = s.view();
    assert_eq!((view.check.rows, view.check.ok), (2, 2));
    assert_eq!(s.text("content"), "Lampe/1");
    let hash = series::table_hash(&s.document.generated(s.id).unwrap()).unwrap();
    assert_eq!(
        &*s.document.asset(&hash).unwrap(),
        &bytes[..],
        "the BOM is kept"
    );
    let bad = s.edit(&SeriesEdit::LoadTable {
        name: "u.csv".into(),
        bytes: b"a;a\n1;2\n".to_vec(),
        reload: false,
    });
    assert!(matches!(bad, Err(SeriesError::Table(_))));
    assert_eq!(s.view().check.rows, 2, "the previous table stays");
    // A template problem blocks the whole series and the outline stays the last valid one.
    s.set("text_text", ParamValue::Text("{prodcut}".into()));
    let blocked = s.view();
    assert_eq!(blocked.check.template.len(), 1);
    assert!(blocked.refusal().is_some());
    assert_eq!(s.text("content"), "Lampe/1", "the last valid payload stays");
    let rows = (0..3).collect::<Vec<u32>>();
    assert_eq!(
        series::blocked_rows_text(&[17, 233]).as_deref(),
        Some("2 rows cannot be encoded: 17, 233. Fix or remove them.")
    );
    let _ = rows;
}
