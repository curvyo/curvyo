//! Session tests of `specs/0160-embroidery` slice 12 (criteria 134 to 145): an embroidery file
//! imported as paths with Manual operations, and exported again.

use curvyo_document_core::{AnchorId, NewAnchor, NodeId, Point};
use curvyo_embroidery_core::{
    OpKind, Order, OutputFormat, StitchKind, W6_EU7, file_to_page, read, read_dst,
};

use super::super::Session;
use super::EmbroideryPage;
use super::import::EmbroideryImportOutcome;

fn embroidery() -> Session {
    let mut s = Session::new(160_1201);
    s.resize_viewport(1200.0, 800.0);
    s.add_page_of_kind("curvyo.embroidery", None).unwrap();
    s
}

/// A path through `points`, mm from the work-area centre (Y down).
fn path(s: &mut Session, points: &[(f64, f64)]) -> NodeId {
    let c = s.active_embroidery().unwrap().centre();
    let anchors: Vec<NewAnchor> = points
        .iter()
        .zip(1..)
        .map(|(&(x, y), k)| NewAnchor::corner(AnchorId::new(1, k), Point::new(c.x + x, c.y + y)))
        .collect();
    s.document.create_path(&anchors, false)
}

/// `adrs.md` EM45: the Manual stitch keeps every node as a needle point, a repeated node and a
/// one-node path included, so an imported run sews as the file did.
#[test]
fn em45_a_manual_stitch_sews_a_repeated_node_and_a_one_node_path() {
    let mut s = embroidery();
    let line = path(&mut s, &[(0.0, 0.0), (5.0, 0.0), (5.0, 0.0), (10.0, 0.0)]);
    let dot = path(&mut s, &[(20.0, -3.0)]);
    s.selection.set(&[line, dot]);
    s.press_embroidery_kind("manual", false).unwrap();
    let export = s.embroidery_export().unwrap();
    let read = read_dst(&export.bytes).unwrap();
    let needles: Vec<(i32, i32)> = read
        .stitches
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .map(|st| (st.at.x.get(), st.at.y.get()))
        .collect();
    assert_eq!(needles, [(0, 0), (50, 0), (50, 0), (100, 0), (200, 30)]);
}

const MVP_DST: &[u8] = include_bytes!(
    "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.dst"
);

/// The children of `node` in z-order, bottom first.
fn children(s: &Session, node: NodeId) -> Vec<NodeId> {
    s.document.children(Some(node))
}

fn name(s: &Session, node: NodeId) -> String {
    s.document
        .node_registers(node)
        .and_then(|r| r.name)
        .unwrap_or_default()
}

fn imported(s: &mut Session, bytes: &[u8], file: &str) -> (usize, usize) {
    match s.import_embroidery(bytes, file).unwrap() {
        EmbroideryImportOutcome::Imported { paths, groups } => (paths, groups),
        EmbroideryImportOutcome::Nothing(notice) => panic!("{notice}"),
    }
}

/// Criteria 135, 136, 138: the two-colour DST becomes one layer named after the file with a
/// group per colour block and a path per run, two Manual operations in drawing order, the
/// fallback threads, and one undo takes it all back.
#[test]
fn criterion_135_136_a_dst_becomes_a_layer_of_groups_and_manual_operations_in_one_step() {
    let mut s = embroidery();
    let before = s.active_embroidery().unwrap().operations.len();
    let file = read(OutputFormat::Dst, MVP_DST);
    let blocks = file.blocks();
    let (paths, groups) = imported(&mut s, MVP_DST, "poster.dst");
    assert_eq!(groups, 2);
    assert_eq!(paths, blocks.iter().map(|b| b.runs.len()).sum::<usize>());
    let layer = *s.document.children(None).last().unwrap();
    assert_eq!(name(&s, layer), "poster");
    let made = children(&s, layer);
    assert_eq!(
        made.iter().map(|&g| name(&s, g)).collect::<Vec<_>>(),
        ["Colour 1", "Colour 2"]
    );
    assert_eq!(s.selection.ids(), made.as_slice(), "the groups selected");
    // Each run an open path of corner nodes, file order bottom first, a 0.3 mm stroke in its
    // block's thread and no fill.
    let centre = s.active_embroidery().unwrap().centre();
    for (group, block) in made.iter().zip(&blocks) {
        let runs = children(&s, *group);
        assert_eq!(runs.len(), block.runs.len());
        let colour = file.block_colour(block.index).channels();
        for (path, run) in runs.iter().zip(&block.runs) {
            let p = s.document.path(*path).unwrap();
            assert!(!p.closed);
            assert!(!p.style.fill.enabled);
            assert!((p.style.stroke.width.as_mm() - 0.3).abs() < 1e-9);
            let c = p.style.stroke.color;
            assert_eq!((c.r, c.g, c.b), colour);
            let points: Vec<Point> = p.anchors.iter().map(|a| a.point).collect();
            let want: Vec<Point> = run.iter().map(|&at| file_to_page(centre, at)).collect();
            assert_eq!(points.len(), want.len());
            for (g, w) in points.iter().zip(&want) {
                assert!((g.x - w.x).abs() < 1e-9 && (g.y - w.y).abs() < 1e-9);
            }
        }
    }
    let page = s.active_embroidery().unwrap();
    let ops = &page.operations[before..];
    assert_eq!(
        ops.iter().map(|o| o.name.as_str()).collect::<Vec<_>>(),
        ["poster 1", "poster 2"]
    );
    for (op, block) in ops.iter().zip(&blocks) {
        assert_eq!(EmbroideryPage::kind_of(op), Some(OpKind::Manual));
        let (_, thread, _) = EmbroideryPage::settings_of(OpKind::Manual, op);
        assert_eq!(thread, file.block_colour(block.index));
        assert_eq!(EmbroideryPage::sewing_of(op).0.order, Order::Drawing);
    }
    // Criterion 138: DST stores no colours, so the first two fallback threads.
    assert_eq!(file.block_colour(0).hex(), "#1A1A1A");
    assert_eq!(file.block_colour(1).hex(), "#C62828");
    s.undo();
    assert!(!s.document.contains_node(layer));
    assert_eq!(s.active_embroidery().unwrap().operations.len(), before);
}

/// Criterion 137: on a page of another kind the design is centred on the view by its needle
/// points and no operation is made.
#[test]
fn criterion_137_on_another_page_no_operation_and_the_view_centre() {
    let mut s = Session::new(160_1371);
    s.resize_viewport(1200.0, 800.0);
    let (paths, _) = imported(&mut s, MVP_DST, "poster.dst");
    assert!(paths > 0);
    let layer = *s.document.children(None).last().unwrap();
    let mut points = Vec::new();
    for group in children(&s, layer) {
        for path in children(&s, group) {
            points.extend(
                s.document
                    .path(path)
                    .unwrap()
                    .anchors
                    .iter()
                    .map(|a| a.point),
            );
        }
    }
    let span = |f: fn(&Point) -> f64| {
        let lo = points.iter().map(f).fold(f64::INFINITY, f64::min);
        let hi = points.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        f64::midpoint(lo, hi)
    };
    let target = s.import_centre();
    assert!((span(|p| p.x) - target.x).abs() < 1e-6);
    assert!((span(|p| p.y) - target.y).abs() < 1e-6);
}

/// Criterion 139: a file that yields no needle point adds nothing and says so; a file cut after
/// its first stitches imports what was read without a message.
#[test]
fn criterion_139_nothing_read_is_a_notice_and_a_cut_file_imports_its_start() {
    let mut s = embroidery();
    let layers = s.document.children(None).len();
    for bytes in [&[][..], b"not stitches", &MVP_DST[..512]] {
        assert_eq!(
            s.import_embroidery(bytes, "poster.dst").unwrap(),
            EmbroideryImportOutcome::Nothing("Nothing in poster.dst could be imported.".to_owned())
        );
    }
    assert_eq!(s.document.children(None).len(), layers);
    let (paths, _) = imported(&mut s, &MVP_DST[..MVP_DST.len() / 2], "poster.dst");
    assert!(paths > 0);
}

/// Criteria 136, 140: VP3 thread names name the groups and the operations, so a re-export
/// writes them back.
#[test]
fn criterion_136_vp3_thread_names_name_the_groups_and_operations() {
    let bytes = include_bytes!(
        "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.vp3"
    );
    let mut s = embroidery();
    imported(&mut s, bytes, "poster.vp3");
    let layer = *s.document.children(None).last().unwrap();
    let groups: Vec<String> = children(&s, layer).iter().map(|&g| name(&s, g)).collect();
    assert_eq!(groups, ["Running 1", "Satin 1"]);
    let ops: Vec<String> = s
        .active_embroidery()
        .unwrap()
        .operations
        .iter()
        .map(|o| o.name.clone())
        .collect();
    assert!(ops.ends_with(&["Running 1".to_owned(), "Satin 1".to_owned()]));
}

/// Criterion 142: the summary counts the imported design's stitches from the export's builder.
#[test]
fn criterion_142_the_summary_counts_the_imported_stitches() {
    let mut s = embroidery();
    imported(&mut s, MVP_DST, "poster.dst");
    let view: serde_json::Value = serde_json::from_str(&s.embroidery_view_json()).unwrap();
    let file = read(OutputFormat::Dst, MVP_DST);
    let needles = file
        .stitches
        .iter()
        .filter(|st| st.kind == StitchKind::Normal)
        .count();
    let stitches = view["total"]["stitches"].as_str().unwrap().replace(',', "");
    assert!(
        stitches.starts_with(&format!("{needles} stitches")),
        "{stitches}"
    );
}

/// Every writer golden of slices 1 and 3 to 11.
const GOLDENS: &[(&str, &[u8])] = &[
    (
        "embroidery_bean.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_bean.dst"),
    ),
    (
        "embroidery_circular.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_circular.dst"),
    ),
    (
        "embroidery_contour_hole.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_contour_hole.dst"
        ),
    ),
    (
        "embroidery_contour_inner.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_contour_inner.dst"
        ),
    ),
    (
        "embroidery_contour_spiral.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_contour_spiral.dst"
        ),
    ),
    (
        "embroidery_direction.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_direction.dst"
        ),
    ),
    (
        "embroidery_estitch.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_estitch.dst"),
    ),
    (
        "embroidery_fabric_knit.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_fabric_knit.dst"
        ),
    ),
    (
        "embroidery_fill_start_end.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_fill_start_end.dst"
        ),
    ),
    (
        "embroidery_gradient_blend.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_gradient_blend.dst"
        ),
    ),
    (
        "embroidery_guided_copy.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_guided_copy.dst"
        ),
    ),
    (
        "embroidery_guided_offset.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_guided_offset.dst"
        ),
    ),
    (
        "embroidery_long_jump.exp",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.exp"
        ),
    ),
    (
        "embroidery_long_jump.jef",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.jef"
        ),
    ),
    (
        "embroidery_long_jump.pes",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.pes"
        ),
    ),
    (
        "embroidery_long_jump.u01",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.u01"
        ),
    ),
    (
        "embroidery_long_jump.vp3",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.vp3"
        ),
    ),
    (
        "embroidery_long_jump.xxx",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_long_jump.xxx"
        ),
    ),
    (
        "embroidery_manual.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_manual.dst"),
    ),
    (
        "embroidery_meander.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_meander.dst"),
    ),
    (
        "embroidery_mvp_two_colours.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.dst"
        ),
    ),
    (
        "embroidery_mvp_two_colours.exp",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.exp"
        ),
    ),
    (
        "embroidery_mvp_two_colours.jef",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.jef"
        ),
    ),
    (
        "embroidery_mvp_two_colours.pes",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.pes"
        ),
    ),
    (
        "embroidery_mvp_two_colours.u01",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.u01"
        ),
    ),
    (
        "embroidery_mvp_two_colours.vp3",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.vp3"
        ),
    ),
    (
        "embroidery_mvp_two_colours.xxx",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_mvp_two_colours.xxx"
        ),
    ),
    (
        "embroidery_right_to_left.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_right_to_left.dst"
        ),
    ),
    (
        "embroidery_ripple.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_ripple.dst"),
    ),
    (
        "embroidery_running.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_running.dst"),
    ),
    (
        "embroidery_satin_column_rails.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_rails.dst"
        ),
    ),
    (
        "embroidery_satin_column_ring.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_ring.dst"
        ),
    ),
    (
        "embroidery_satin_column_underlays.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_underlays.dst"
        ),
    ),
    (
        "embroidery_satin_column_width.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_satin_column_width.dst"
        ),
    ),
    (
        "embroidery_satin.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_satin.dst"),
    ),
    (
        "embroidery_tatami.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_tatami.dst"),
    ),
    (
        "embroidery_tatami_end_rows.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_tatami_end_rows.dst"
        ),
    ),
    (
        "embroidery_tatami_underlay.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_tatami_underlay.dst"
        ),
    ),
    (
        "embroidery_travel_hole.dst",
        include_bytes!(
            "../../../../curvyo-embroidery-core/tests/fixtures/embroidery_travel_hole.dst"
        ),
    ),
    (
        "embroidery_trims.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_trims.dst"),
    ),
    (
        "embroidery_zigzag.dst",
        include_bytes!("../../../../curvyo-embroidery-core/tests/fixtures/embroidery_zigzag.dst"),
    ),
];

/// The needle points and colour changes of a stitch file, in order.
fn needles_and_changes(name: &str, bytes: &[u8]) -> Vec<(i32, i32, bool)> {
    read(OutputFormat::of_file_name(name).unwrap(), bytes)
        .stitches
        .iter()
        .filter(|s| matches!(s.kind, StitchKind::Normal | StitchKind::ColourChange))
        .map(|s| {
            (
                s.at.x.get(),
                s.at.y.get(),
                s.kind == StitchKind::ColourChange,
            )
        })
        .collect()
}

/// Criterion 140: each golden imported onto an EU7 page named as its golden's page and exported
/// in its own format is byte-identical to the golden. The golden sewn with Trim after Always and
/// Never in one colour gets the rule's trims (criterion 140's Proposal), so only its needle points
/// and colour changes come back (`plan.md` E12, finding).
#[test]
fn criterion_140_every_golden_imported_and_exported_again_is_byte_identical() {
    let mut differ = Vec::new();
    for (k, &(file, golden)) in GOLDENS.iter().enumerate() {
        let mut s = Session::new(160_1400 + k as u64);
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        let (stem, extension) = file.rsplit_once('.').unwrap();
        let label = stem.trim_start_matches("embroidery_");
        let page = s.active_embroidery().unwrap().page.id;
        assert!(s.rename_page(&page, label));
        if extension != "dst" {
            let id = s.duplicate_machine(W6_EU7.id, [7; 16], 1).unwrap();
            assert!(s.pick_embroidery_profile(&id));
            assert!(s.set_machine_value(&id, "output", extension, 2).is_ok());
            assert!(s.follow_machine(), "Update pages");
        }
        if file == "embroidery_trims.dst" {
            assert!(s.set_embroidery_trim_over("10").unwrap());
        }
        imported(&mut s, golden, file);
        let export = s.embroidery_export().unwrap();
        assert_eq!(export.extension, extension);
        assert_eq!(
            needles_and_changes(file, &export.bytes),
            needles_and_changes(file, golden),
            "{file}"
        );
        if file != "embroidery_trims.dst" && export.bytes != golden {
            differ.push(file);
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}

/// Criterion 134, `ux-notes.md` 25.1: the Import button's batch routes an embroidery file by its
/// extension, the drop point does not move it off the file's origin on an embroidery page, and a
/// file with nothing to read gets the notice.
#[test]
fn criterion_134_the_import_batch_routes_an_embroidery_file_by_its_extension() {
    let mut s = embroidery();
    let before = s.active_embroidery().unwrap().operations.len();
    s.import_begin(Some((40.0, 30.0)));
    s.import_add(MVP_DST, "poster.DST");
    let outcome = s.import_finish(false);
    assert_eq!(outcome.imported, 2, "the two groups");
    assert!(outcome.notice.is_empty() && !outcome.alert);
    let page = s.active_embroidery().unwrap();
    assert_eq!(page.operations.len(), before + 2);
    let layer = *s.document.children(None).last().unwrap();
    let first = children(&s, children(&s, layer)[0])[0];
    let file = read(OutputFormat::Dst, MVP_DST);
    let at = file.blocks()[0].runs[0][0];
    let p = s.document.path(first).unwrap().anchors[0].point;
    let want = file_to_page(page.centre(), at);
    assert!((p.x - want.x).abs() < 1e-9 && (p.y - want.y).abs() < 1e-9);
    s.import_begin(None);
    s.import_add(&MVP_DST[..512], "empty.dst");
    let outcome = s.import_finish(false);
    assert_eq!(outcome.imported, 0);
    assert!(
        outcome
            .notice
            .contains("Nothing in empty.dst could be imported.")
    );
}
