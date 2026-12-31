//! A project built from scratch saves the same `document.loro` every time it is built in one
//! process (`specs/s3ax-same-bytes-everywhere` task 6.6, ADR vtqk decision 16): every plain map
//! the codecs write is built in key order, never from a `std` `HashMap`, whose random seed is new
//! per instance. One project reaches the codecs below and is built twice with the same peer id;
//! each build draws its own `HashMap` seeds, so a codec that still iterates one fails here.
//!
//! This holds the bytes equal **on one target**. Native against wasm needs a change to Loro's own
//! encoder (Frage 3mp4) and is not tested here.

#![allow(clippy::unwrap_used, missing_docs)]

use std::sync::Arc;

use curvyo_document_core::{
    AdjustEntry, AdjustStep, AdjustmentsWrite, Affine, AnchorId, Angle, AssetHash, ByteCount,
    CameFrom, CarrierRef, CellKey, CircleOptions, Color, Created, DevicesList, Document,
    DocumentSize, FillPaint, FontKind, FontRef, FragmentTarget, GeneratedRecord, GridOptions,
    ImplicitTracePart, Length, LibraryKind, LibraryList, NewAnchor, NewImage, NewOutputPage,
    NewTraceRegion, OffsetLines, OnPathLabel, OnPathValues, OnlineOrigin, PartPaint, Percent,
    Point, RanStep, RecentEntry, RecoveryCodeEntry, RectBounds, SpacingMode, StepResult,
    StoredDither, StyleEdit, TextLayoutValues, ThreadLink, ThreadPaint, TilingCell, TilingLayout,
    TilingRecipe, TilingRequest, TilingResult, TracePartRef, TracePartSettings, TraceRegionKind,
    UnitPoint, UnixMillis, Variance, Vec2, WorkspaceList, WorkspaceSummary,
    registration_mark_corners,
};
use serde_json::json;

const PICTURE: &[u8] = include_bytes!("../../curvyo-image-core/tests/fixtures/pixels/png_rgb8.png");

fn step(kind: &str, fields: &[(&str, i64)]) -> AdjustStep {
    AdjustStep {
        kind: kind.to_owned(),
        enabled: true,
        fields: fields.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
    }
}

fn square(d: &Document, x: f64, first: u64) -> curvyo_document_core::NodeId {
    let ids: Vec<AnchorId> = (0..4).map(|i| AnchorId::new(9, first + i)).collect();
    d.create_path(
        &[
            NewAnchor::corner(ids[0], Point::new(x, 0.0)),
            NewAnchor::corner(ids[1], Point::new(x + 10.0, 0.0)),
            NewAnchor::corner(ids[2], Point::new(x + 10.0, 10.0)),
            NewAnchor::corner(ids[3], Point::new(x, 10.0)),
        ],
        true,
    )
}

fn sans() -> FontRef {
    FontRef {
        family: "Source Sans 3".to_owned(),
        style: "Regular".to_owned(),
        face_hash: "c".repeat(64),
        face_index: 0,
        kind: FontKind::SingleLine,
    }
}

/// Image with a stack of steps and a trace mask: `image_adjust_codec`, `trace_mask_codec`,
/// `manufacturing_codec`'s plain settings map.
fn images(d: &Document) {
    let ids = d
        .add_images(&[NewImage {
            bytes: Arc::from(PICTURE),
            placement: Affine::new(40.0, 0.0, 0.0, 30.0, 10.0, 20.0),
            name: "PNG".to_owned(),
        }])
        .unwrap();
    let stack = vec![
        AdjustEntry::Step(step(
            "levels",
            &[("black_pct", 5), ("white_pct", 95), ("gamma_centi", 130)],
        )),
        AdjustEntry::Step(step("denoise", &[("strength_pct", 40), ("detail_pct", 60)])),
    ];
    let derived = d
        .insert_derived_asset(include_bytes!(
            "../../curvyo-image-core/tests/fixtures/adjust/upscale_stored_2x.png"
        ))
        .unwrap();
    let mut stack = stack;
    stack.push(AdjustEntry::Ran(RanStep {
        step: step("upscale", &[("factor", 2)]),
        result: StepResult {
            asset: derived,
            model: "model".to_owned(),
            model_version: "1".to_owned(),
            input_hash: AssetHash::of(b"model"),
            width_px: 128,
            height_px: 128,
        },
    }));
    let write = AdjustmentsWrite {
        steps: Some(stack),
        dither: Some(StoredDither {
            mode: "floyd_steinberg".to_owned(),
            fields: [("serpentine".to_owned(), 1), ("level".to_owned(), 50)].into(),
        }),
        ..AdjustmentsWrite::default()
    };
    assert!(d.edit_image_adjustments(ids[0], &write).unwrap());
    let first = ImplicitTracePart {
        outside: false,
        settings: serde_json::from_value::<TracePartSettings>(
            json!({"threshold": 50, "smooth": 80, "method": "brightness"}),
        )
        .unwrap(),
    };
    let region = |kind, subtract, list: &[(f64, f64)]| NewTraceRegion {
        kind,
        subtract,
        points: list.iter().map(|&(u, v)| UnitPoint::new(u, v)).collect(),
    };
    d.draw_trace_region(
        ids[0],
        TracePartRef::Implicit(&first),
        &region(TraceRegionKind::Rect, false, &[(0.0, 0.0), (0.5, 1.0)]),
    )
    .unwrap();
    d.draw_trace_region(
        ids[0],
        TracePartRef::Stored("0"),
        &region(TraceRegionKind::Rect, true, &[(0.2, 0.2), (0.3, 0.35)]),
    )
    .unwrap();
    let two = d
        .add_trace_part(
            ids[0],
            &first,
            &serde_json::from_value::<TracePartSettings>(
                json!({"threshold": null, "smooth": 20, "method": "pick_colours",
                       "swatches": ["#ff0000"], "output": "multi", "colours": 4}),
            )
            .unwrap(),
        )
        .unwrap();
    d.set_trace_part_outside(ids[0], &two, true).unwrap();
    // A linked clone of the masked image: `clone_codec`.
    d.linked_clone(&[ids[0]], &[]).unwrap();
}

/// A pattern fill, a text on a path: `pattern_codec`, `text_codec`, `text_path_codec`.
fn fills_and_text(d: &Document) {
    let rect = d.create_rect(RectBounds {
        origin: Point::new(0.0, 100.0),
        width: Length::from_mm(40.0),
        height: Length::from_mm(40.0),
    });
    d.edit_style(&[rect], &StyleEdit::FillPaint(FillPaint::Pattern))
        .unwrap();
    // A thread link on the stroke: `thread_link`.
    let link = ThreadLink {
        maker: "Madeira".to_owned(),
        code: "1147".to_owned(),
        name: Some("Red".to_owned()),
        palette: "8d3f1c1e-0000-4000-8000-000000000000".to_owned(),
        rgb: Color {
            r: 200,
            g: 10,
            b: 20,
        },
    };
    d.edit_style_linked(
        &[rect],
        &StyleEdit::StrokeColor(link.rgb),
        Some((ThreadPaint::Stroke, &link)),
    )
    .unwrap();
    let text = d
        .create_text(
            "Hi",
            &sans(),
            Length::from_mm(10.0),
            Affine::translation(Vec2::new(5.0, 7.0)),
            &TextLayoutValues::DEFAULT,
        )
        .unwrap();
    let carrier = d.create_path(
        &[
            NewAnchor::corner(AnchorId::new(8, 1), Point::new(0.0, 50.0)),
            NewAnchor::corner(AnchorId::new(8, 2), Point::new(100.0, 50.0)),
        ],
        false,
    );
    let on = CarrierRef {
        node: carrier,
        outline: 0,
    };
    d.put_text_on_path(text, on, &OnPathValues::at(Length::from_mm(0.0)), true)
        .unwrap();
    let mirrored = OnPathValues::at(Length::from_mm(3.0)).mirrored();
    d.set_text_path(&[(text, mirrored)], OnPathLabel::Mirror)
        .unwrap();
    // Remove the carrier: the kept copy.
    d.delete_objects(&[carrier]).unwrap();
}

/// A laser page with a placed drawing and measured marks: `print_and_cut_codec` and the
/// placement link of `manufacturing_codec`.
fn laser(d: &Document) {
    let drawing = d.pages()[0].clone();
    let laser = d
        .add_output_page(NewOutputPage {
            process: "curvyo.laser",
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap()
        .id;
    d.insert_registration_marks(registration_mark_corners(
        (Point::new(0.0, 0.0), Point::new(210.0, 297.0)),
        Some((Point::new(60.0, 60.0), Point::new(100.0, 100.0))),
    ))
    .unwrap();
    let placement = d
        .place_page(
            &laser,
            &drawing.id,
            Affine::translation(Vec2::new(20.0, 0.0)),
        )
        .unwrap();
    d.set_print_and_cut_measure(placement, 1, Some([30_000, 290_000]))
        .unwrap();
    d.set_print_and_cut_measure(placement, 2, Some([220_000, -5_250]))
        .unwrap();
    d.set_print_and_cut_tolerance(placement, 400).unwrap();
}

/// An imported page and group: `came_from`.
fn imported(d: &Document) {
    let source = Document::new(11);
    let a = square(&source, 0.0, 0);
    let b = square(&source, 20.0, 4);
    let group = source.group_objects(&[a, b]).unwrap();
    source.rename_node(group, "Handle").unwrap();
    let page = source.extract_fragment(&[group], Some("first")).unwrap();
    let record = CameFrom {
        document: "Box job".into(),
        page: "Lid".into(),
        page_id: "11-4".into(),
        item: None,
        at: UnixMillis::new(1_764_000_000_000),
        online: Some(OnlineOrigin {
            address: "https://example.org/a".into(),
            spdx: "CC-BY-4.0".into(),
            licence: "CC BY 4.0".into(),
            licence_url: "https://example.org/l".into(),
            author: "Jane".into(),
            credit: Some("Box by Jane".into()),
        }),
    };
    d.insert_fragment(
        &page,
        FragmentTarget::Page,
        &record,
        &(0..page.anchor_count() as u64)
            .map(|i| AnchorId::new(1, 100 + i))
            .collect::<Vec<_>>(),
    )
    .unwrap();
}

/// A tiling with a grid, a circle and a variance, over a path: `tiling_codec`.
fn tiled(d: &Document) {
    let source = square(d, 100.0, 40);
    let recipe = TilingRecipe {
        layout: TilingLayout::Grid,
        grid: GridOptions {
            columns: 3,
            rows: 2,
            spacing_x: Length::from_mm(2.0),
            spacing_y: Length::from_mm(3.0),
            spacing_mode: SpacingMode::Gap,
            mirror_rows: true,
            mirror_columns: false,
            offset: OffsetLines::Rows,
            shift: Percent::new(50.0),
        },
        circle: CircleOptions {
            count: 4,
            centre: Vec2::new(-20.0, 0.0),
            radius: Length::from_mm(20.0),
            start: Angle::from_radians(0.0),
            sweep: Angle::from_radians(std::f64::consts::TAU),
            face_centre: true,
        },
        variance: Variance::default(),
        seed: 4_000_000_000,
        result: TilingResult::Clones,
        keep_source: true,
    };
    let cells: Vec<TilingCell> = (0..2)
        .flat_map(|row| (0..3).map(move |column| CellKey { row, column }))
        .filter(|key| *key != CellKey::ORIGIN)
        .map(|key| TilingCell {
            key,
            affine: Affine::translation(Vec2::new(f64::from(key.column) * 14.0, 0.0)),
            opacity: Percent::new(-10.0),
            hue: Angle::from_radians(f64::from(key.column)),
        })
        .collect();
    let request = TilingRequest {
        tiling: None,
        sources: vec![source],
        cells,
        recipe,
        conversions: Vec::new(),
    };
    let mut next = 5000_u64;
    d.apply_tiling(&request, &mut || {
        next += 1;
        AnchorId::new(32, next)
    })
    .unwrap();
}

/// A generated leaf with part paints: `generated_codec`.
fn generated(d: &Document) {
    let mut params = serde_json::Map::new();
    params.insert("module".into(), json!({"mm": 2.0}));
    params.insert("teeth".into(), json!({"count": 24}));
    params.insert("keyway".into(), json!({"on": false}));
    params.insert("web".into(), json!({"choice": "solid"}));
    let square = vec![
        0.0, 0.0, 0.0, 0.0, 20.0, 0.0, 20.0, 0.0, 20.0, 20.0, 0.0, 20.0, 0.0, 0.0,
    ];
    let record = GeneratedRecord {
        kind: "curvyo.generators/gear".into(),
        seed: 4_000_000_001,
        params,
        parts: vec![vec![square]],
        part_keys: vec!["body".to_owned()],
        part_paints: [(
            "body".to_owned(),
            PartPaint {
                fill: Color { r: 1, g: 2, b: 3 },
                job: false,
            },
        )]
        .into(),
    };
    d.create_generated(&record, Affine::new(0.0, 1.0, -1.0, 0.0, 100.0, 50.0))
        .unwrap();
}

fn project() -> Document {
    let d = Document::new(1);
    images(&d);
    fills_and_text(&d);
    laser(&d);
    imported(&d);
    tiled(&d);
    generated(&d);
    d
}

#[test]
fn a_project_built_twice_in_one_process_saves_the_same_document_loro() {
    let first = project().export_loro_snapshot().unwrap();
    for _ in 0..8 {
        let again = project().export_loro_snapshot().unwrap();
        assert_eq!(first, again, "document.loro differs between two builds");
    }
}

/// The three list documents: devices (devices, workspaces, machines, recents, summaries), the
/// library list and the workspace list.
fn lists() -> [Vec<u8>; 3] {
    let devices = DevicesList::new(1);
    devices.set_label([1; 32], "Laptop").unwrap();
    devices.mark_browser([1; 32]).unwrap();
    devices
        .set_recovery_code(
            [2; 32],
            "Code",
            RecoveryCodeEntry {
                made: Some(1_700_000_000),
                used: Some(1_700_000_100),
                used_for: Some([3; 32]),
                backup_id: Some([4; 16]),
                backup_write: Some([5; 64]),
            },
        )
        .unwrap();
    devices.switch_workspace([6; 16], "Shop", true).unwrap();
    devices.leave_workspace([7; 16], "Old").unwrap();
    devices
        .set_machine(
            [8; 16],
            "Laser",
            Some([9; 32]),
            &["a".to_owned(), "b".to_owned()],
        )
        .unwrap();
    devices
        .set_summary(
            [6; 16],
            &WorkspaceSummary {
                modified: Some(UnixMillis::new(1_764_000_000_000)),
                bytes: Some(ByteCount(4096)),
                documents: Some(3),
            },
        )
        .unwrap();
    devices
        .record_opening(&RecentEntry {
            document: [10; 16],
            workspace: [6; 16],
            at: UnixMillis::new(1_764_000_000_000),
            name: "Box".to_owned(),
            folders: vec!["A".to_owned(), "B".to_owned()],
        })
        .unwrap();
    let library = LibraryList::new(1);
    library
        .set(
            LibraryKind::Machine,
            "0b3f2c5e-1a2b-4c3d-8e4f-0123456789ab",
            "record text",
        )
        .unwrap();
    let workspace = WorkspaceList::new(1);
    let folder = workspace
        .create_folder(
            None,
            "Jobs",
            Created {
                at: 10,
                id: [1; 16],
            },
        )
        .unwrap();
    let document = workspace
        .create_document(
            Some(folder),
            "Box",
            [2; 16],
            Created {
                at: 11,
                id: [3; 16],
            },
        )
        .unwrap();
    workspace.delete(document, "me", 12).unwrap();
    [
        devices.snapshot().unwrap(),
        library.snapshot().unwrap(),
        workspace.snapshot().unwrap(),
    ]
}

#[test]
fn the_three_lists_built_twice_in_one_process_save_the_same_bytes() {
    let first = lists();
    for _ in 0..8 {
        assert_eq!(first, lists());
    }
}
