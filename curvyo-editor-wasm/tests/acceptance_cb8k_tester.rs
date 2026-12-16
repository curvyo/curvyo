//! Tester acceptance cases for `specs/cb8k-image-sharpen` slice 2 through the public `Session`,
//! written from the criteria before the implementation was read: the Preset strip and the group
//! behind Expert (24, 25), Laser (auto) and its derived line (19, 20), the Remove background
//! toggle as a view of the stack with its consent state (21, 22, 23), old presets and steps still
//! burn as before (26) and a new picture on a laser page versus any other page (27).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::too_many_lines,
    clippy::needless_pass_by_value,
    missing_docs
)]

use std::path::PathBuf;
use std::sync::Arc;

use curvyo_document_core::{
    Affine, Direction, Document, DocumentSize, NewImage, NewOperation, NewOutputPage, NodeId,
    ObjectSnapshot, Point, Timestamp, pack, unpack,
};
use curvyo_editor_wasm::{Session, Tool};
use serde_json::Value;

const LASER: &str = "curvyo.laser";

fn golden(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../curvyo-image-core/tests/fixtures/adjust")
            .join(format!("{name}.png")),
    )
    .unwrap()
}

/// The four goldens of criterion 18 with the kind word and dither each should give.
const KINDS: [(&str, &str, &str); 4] = [
    ("photo", "Photo", "atkinson"),
    ("graphic", "Graphics", "ordered"),
    ("pen", "Line art", "threshold"),
    ("kind_stamp", "Black and white", "threshold"),
];

struct Fx {
    s: Session,
    page: String,
}

fn configure(s: &mut Session, page: &str) {
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.load_machine_profiles_json("[]");
    s.set_clock(|| Timestamp::from_secs(1_762_948_800));
    assert!(s.activate_page(page));
    s.load_materials(&[], None);
    let _ = s.save_machine_profile([13; 16], 1_000);
    let _ = s.set_machine_name("Diode 10 W");
}

/// A laser page, optionally holding `bytes` as an 8 x 8 mm picture in one Image operation at
/// Interval 0.1, picture selected; with `None` an empty laser page for imports.
fn laser(bytes: Option<&[u8]>, prep: impl FnOnce(&Document, NodeId)) -> Fx {
    let d = Document::new(1);
    let made = d
        .add_output_page(NewOutputPage {
            process: LASER,
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let page = d.pages().into_iter().find(|p| p.id == made.id).unwrap();
    let m = page.kind.manufacturing().unwrap();
    let o = page.origin;
    let mut image = None;
    if let Some(bytes) = bytes {
        let id = d
            .add_images(&[NewImage {
                bytes: Arc::from(bytes),
                placement: Affine::new(8.0, 0.0, 0.0, 8.0, o.x + 20.0, o.y + 20.0),
                name: "Photo 1".to_owned(),
            }])
            .unwrap()[0];
        d.add_operation(
            m,
            &NewOperation {
                kind: "image",
                name: "Image 1",
                settings: None,
            },
            0,
            &[vec![id]],
        )
        .unwrap();
        prep(&d, id);
        image = Some(id);
    }
    let mut s = Session::open(7, &pack(&d, "cb8k-tester").unwrap()).unwrap();
    configure(&mut s, &page.id);
    if bytes.is_some() {
        let op = d_operation(&s);
        assert!(s.edit_operation_setting(op, "main", "power", 60.0).is_ok());
        assert!(
            s.edit_operation_setting(op, "main", "speed", 3000.0)
                .is_ok()
        );
        let _ = s.edit_operation_option(op, "interval", 0.1);
        let _ = s.edit_operation_option(op, "overscan", 0.0);
    }
    s.wipe_history();
    let mut fx = Fx { s, page: page.id };
    if image.is_some() {
        select_picture(&mut fx);
    }
    fx
}

fn doc(s: &Session) -> Document {
    unpack(99, &s.pack("0.1.0").unwrap()).unwrap()
}

fn d_operation(s: &Session) -> NodeId {
    let d = doc(s);
    let page = d
        .pages()
        .into_iter()
        .find(|p| p.kind.manufacturing().is_some())
        .unwrap();
    d.operations(page.kind.manufacturing().unwrap()).unwrap()[0].id
}

fn images(s: &Session) -> Vec<(NodeId, Affine)> {
    doc(s)
        .read_objects()
        .objects
        .iter()
        .filter_map(|o| match o {
            ObjectSnapshot::Image(i) => Some((i.id, i.placement)),
            _ => None,
        })
        .collect()
}

fn picture_id(s: &Session) -> NodeId {
    images(s).last().expect("a picture").0
}

fn click(s: &mut Session, at: Point) {
    s.pointer_hover(at, false, false);
    s.pointer_down(at, false);
    s.pointer_up(at, false, false);
}

/// Selects picture `id` by a click into its frame.
fn select(fx: &mut Fx, id: NodeId) {
    let placement = images(&fx.s).into_iter().find(|i| i.0 == id).unwrap().1;
    click(&mut fx.s, Point::new(placement.e + 1.0, placement.f + 1.0));
    assert!(fx.s.adjustments_view().is_some(), "the picture is selected");
}

fn select_picture(fx: &mut Fx) {
    let id = picture_id(&fx.s);
    select(fx, id);
}

fn view(s: &Session) -> Value {
    serde_json::from_str(&s.adjustments_view_json()).unwrap()
}

fn regs(s: &Session, id: NodeId) -> Value {
    serde_json::to_value(doc(s).shown_adjustments(id).unwrap()).unwrap()
}

fn ulen(s: &mut Session) -> usize {
    let _ = s.history_target_name(Direction::Undo);
    s.undo_len()
}

fn undo_name(s: &mut Session) -> String {
    s.history_target_name(Direction::Undo).unwrap_or_default()
}

fn keys(v: &Value) -> Vec<String> {
    v["presets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["key"].as_str().unwrap().to_owned())
        .collect()
}

fn pressed(v: &Value) -> Vec<String> {
    v["presets"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| p["pressed"] == true)
        .map(|p| p["key"].as_str().unwrap().to_owned())
        .collect()
}

fn add_names(v: &Value, group: &str) -> Vec<String> {
    v[group]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            a["kind"]
                .as_str()
                .or(a.as_str())
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// The exported job, or the check lines that block it.
fn export(s: &mut Session) -> Result<Vec<u8>, Vec<String>> {
    s.export_job("Untitled.curvyo")
        .map(|e| e.bytes)
        .ok_or_else(|| {
            let out: Value = serde_json::from_str(&s.output_group_json()).unwrap();
            out["checks"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|c| format!("{}: {}", c["severity"], c["text"]))
                .collect()
        })
}

// ---- criterion 24, 25: behind Expert -----------------------------------------------------------

#[test]
fn c24_the_strip_order_and_the_row_behind_expert() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let first = [
        "laser_auto",
        "photo",
        "graphics",
        "black_white",
        "line_art",
        "expert",
    ];
    assert!(fx.s.pick_adjust_preset("photo"));
    let v = view(&fx.s);
    assert_eq!(
        keys(&v),
        first,
        "with Photo no Dot raster or Newspaper control exists"
    );
    assert_eq!(
        v["presets"][0]["tooltip"],
        "Laser (auto) · Dither: by picture"
    );
    assert!(fx.s.pick_adjust_preset("expert"));
    let v = view(&fx.s);
    assert_eq!(keys(&v)[..6], first);
    assert_eq!(
        keys(&v)[6..],
        ["dot_raster", "newspaper"],
        "after a press of Expert"
    );
    assert_eq!(v["presets"][6]["cell"], "Dot raster");
    assert!(fx.s.pick_adjust_preset("dot_raster"));
    let v = view(&fx.s);
    assert_eq!(
        keys(&v).len(),
        8,
        "a pick of Dot raster keeps the row visible"
    );
    assert_eq!(pressed(&v), ["dot_raster"]);
    let expert = v["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["key"] == "expert")
        .unwrap();
    assert_eq!(expert["open_group"], true, "Expert shows as the open group");
    assert!(fx.s.pick_adjust_preset("newspaper"));
    let v = view(&fx.s);
    assert_eq!(
        (keys(&v).len(), pressed(&v)),
        (8, vec!["newspaper".to_owned()])
    );
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    assert_eq!(keys(&view(&fx.s)), first, "the row closes again");
}

#[test]
fn c25_curves_and_contours_are_offered_only_behind_expert() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    for preset in ["laser_auto", "photo", "graphics", "black_white", "line_art"] {
        assert!(fx.s.pick_adjust_preset(preset));
        let tone = add_names(&view(&fx.s), "add_tone");
        assert!(
            !tone
                .iter()
                .any(|k| k.contains("curves") || k.contains("contours")),
            "{preset}: {tone:?}"
        );
    }
    assert!(fx.s.pick_adjust_preset("expert"));
    let tone = format!("{:?}", view(&fx.s)["add_tone"]);
    assert!(
        tone.contains("curves") && tone.contains("contours") && tone.contains("laser_grey"),
        "{tone}"
    );
}

// ---- criteria 19, 20: Laser (auto) -------------------------------------------------------------

#[test]
fn c19_picking_laser_auto_is_one_undo_step_and_writes_the_dither_of_the_kind() {
    for (name, kind, dither) in KINDS {
        let mut fx = laser(Some(&golden(name)), |_, _| {});
        let id = picture_id(&fx.s);
        let before = regs(&fx.s, id);
        let n = ulen(&mut fx.s);
        assert!(fx.s.pick_adjust_preset("laser_auto"), "{name}");
        assert_eq!(ulen(&mut fx.s), n + 1, "{name}: one undo step");
        assert_eq!(undo_name(&mut fx.s), "Edit adjustments");
        let v = view(&fx.s);
        assert_eq!(pressed(&v), ["laser_auto"]);
        assert_eq!(
            v["dither"]["dither"], dither,
            "{name}: the dither of the detected kind"
        );
        assert_eq!(
            v["derived"]["line"],
            format!("From preset Laser (auto) \u{b7} {kind}"),
            "{name}"
        );
        // The dither is written at the pick and stays when the Strength changes.
        assert!(fx.s.set_adjust_strength(80.0).is_ok());
        assert_eq!(view(&fx.s)["dither"]["dither"], dither);
        assert_eq!(
            view(&fx.s)["derived"]["line"],
            format!("From preset Laser (auto) \u{b7} {kind}"),
            "the line never names the Strength"
        );
        let _ = fx.s.undo();
        let _ = fx.s.undo();
        assert_eq!(
            regs(&fx.s, id),
            before,
            "{name}: undo returns the registers"
        );
    }
}

#[test]
fn c20_the_other_presets_keep_their_line_with_the_strength() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    assert!(fx.s.pick_adjust_preset("photo"));
    assert_eq!(
        view(&fx.s)["derived"]["line"],
        "From preset Photo, Strength 50 %"
    );
}

#[test]
fn c20_make_editable_keeps_dither_strength_the_background_step_and_every_dot() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let id = picture_id(&fx.s);
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    assert!(fx.s.set_adjust_strength(70.0).is_ok());
    assert!(fx.s.set_background_toggle(true).is_some());
    let before = export(&mut fx.s);
    let dither = view(&fx.s)["dither"].clone();
    assert!(fx.s.make_adjust_editable());
    let v = view(&fx.s);
    assert_eq!(pressed(&v), ["expert"]);
    assert_eq!(v["dither"], dither, "the dither is kept");
    assert_eq!(
        regs(&fx.s, id)["adjustments"]["strength"],
        70,
        "the Strength register is kept"
    );
    let steps = format!("{:?}", v["steps"]);
    assert!(
        steps.contains("remove_background"),
        "the toggle's step stays as a row: {steps}"
    );
    assert!(
        steps.contains("laser_grey"),
        "the detected kind's derived steps are the stack"
    );
    assert_eq!(
        export(&mut fx.s),
        before,
        "the dots before and after the click are identical"
    );
    // The same without the toggle, where the job certainly exports.
    let mut plain = laser(Some(&golden("photo")), |_, _| {});
    assert!(plain.s.pick_adjust_preset("laser_auto"));
    assert!(plain.s.set_adjust_strength(70.0).is_ok());
    let before = export(&mut plain.s).expect("a Laser (auto) picture exports");
    assert!(plain.s.make_adjust_editable());
    assert_eq!(
        export(&mut plain.s).unwrap(),
        before,
        "the dots are identical byte for byte"
    );
}

// ---- criteria 21 to 23: the Remove background toggle -------------------------------------------

#[test]
fn c21_the_toggle_is_a_view_of_the_stack_and_only_for_laser_auto() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let id = picture_id(&fx.s);
    assert!(view(&fx.s)["background"].is_null(), "not for Expert");
    assert!(fx.s.pick_adjust_preset("photo"));
    assert!(view(&fx.s)["background"].is_null(), "not for Photo");
    assert!(
        add_names(&view(&fx.s), "add_geometry")
            .iter()
            .any(|k| k == "remove_background")
    );
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    let v = view(&fx.s);
    assert_eq!(
        v["background"]["pressed"], false,
        "not pressed for a new picture"
    );
    assert!(
        !add_names(&v, "add_geometry")
            .iter()
            .any(|k| k == "remove_background"),
        "no Remove background button while Laser (auto)"
    );
    let n = ulen(&mut fx.s);
    let before = regs(&fx.s, id);
    assert!(fx.s.set_ai_model_state("background", "ready", 0));
    assert!(fx.s.set_background_toggle(true).is_some());
    assert_eq!(ulen(&mut fx.s), n + 1, "one undo step");
    assert_eq!(undo_name(&mut fx.s), "Edit adjustments");
    let after = regs(&fx.s, id);
    let text = after.to_string();
    assert!(
        text.contains("remove_background") && text.contains("softness_pct"),
        "{text}"
    );
    assert!(
        text.contains("\"softness_pct\":5") && text.contains("\"threshold_pct\":50"),
        "defaults: {text}"
    );
    assert_eq!(view(&fx.s)["background"]["pressed"], true);
    // Pressed exactly when the stack holds a switched-on step: off keeps the step, switched off.
    assert!(fx.s.set_background_toggle(false).is_some());
    let v = view(&fx.s);
    assert_eq!(v["background"]["pressed"], false);
    assert!(
        regs(&fx.s, id).to_string().contains("remove_background"),
        "the step is kept"
    );
    // On again reuses it (no second step).
    assert!(fx.s.set_background_toggle(true).is_some());
    assert_eq!(
        regs(&fx.s, id)
            .to_string()
            .matches("remove_background")
            .count(),
        after.to_string().matches("remove_background").count()
    );
    // Undo of the first press returns the registers exactly.
    while ulen(&mut fx.s) > n {
        let _ = fx.s.undo();
    }
    assert_eq!(regs(&fx.s, id), before);
}

#[test]
fn c22_the_consent_state_writes_nothing_and_cancel_leaves_no_undo_step() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let id = picture_id(&fx.s);
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    let (n, before) = (ulen(&mut fx.s), regs(&fx.s, id));
    // The host shows the consent line (the model is not on the device) and nothing is written.
    assert!(fx.s.set_ai_model_state("background", "asking", 0));
    let v = view(&fx.s);
    let consent = v["background"]["consent"].as_str().unwrap();
    assert!(
        consent.starts_with("Downloads the ")
            && consent.contains(" MB) once from ")
            && consent.ends_with("Your picture does not leave this computer."),
        "{consent}"
    );
    assert_eq!(v["background"]["pressed"], false);
    assert_eq!((ulen(&mut fx.s), regs(&fx.s, id)), (n, before.clone()));
    // Cancel: back to absent, the toggle not pressed, the stack unchanged, no undo step.
    assert!(fx.s.set_ai_model_state("background", "absent", 0));
    let v = view(&fx.s);
    assert!(v["background"]["consent"].is_null());
    assert_eq!(v["background"]["pressed"], false);
    assert_eq!((ulen(&mut fx.s), regs(&fx.s, id)), (n, before));
}

/// Criterion 22: "while there is no stored result the picture burns without a mask". (`0135`
/// criterion 66 and ADR 0077 §4 say a step without a result skips the picture with a warning;
/// the two criteria disagree and this test asserts the text of cb8k 22.)
#[test]
fn c22_with_the_toggle_on_and_no_stored_result_the_picture_is_skipped_with_a_warning() {
    // Lead decision 2026-12-15 (Proposal): the accepted `0135` criterion 66 and ADR 0077 §4 win
    // over the first wording of criterion 22, a step without a result skips the picture with a
    // warning until it has run.
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    assert!(export(&mut fx.s).is_ok(), "Laser (auto) exports");
    assert!(fx.s.set_ai_model_state("background", "ready", 0));
    assert!(fx.s.set_background_toggle(true).is_some());
    let checks = export(&mut fx.s).expect_err("no stored result: the only picture is skipped");
    assert!(
        checks.iter().any(|c| c.contains("skipped")),
        "the check names the skipped picture: {checks:?}"
    );
}

#[test]
fn c23_another_preset_keeps_the_step_as_a_row_and_restore_original_removes_it() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let id = picture_id(&fx.s);
    assert!(fx.s.pick_adjust_preset("laser_auto"));
    assert!(fx.s.set_ai_model_state("background", "ready", 0));
    assert!(fx.s.set_background_toggle(true).is_some());
    let v = view(&fx.s);
    assert!(
        !format!("{:?}", v["steps"]).contains("remove_background"),
        "while Laser (auto) the step is only the toggle, not a row of the step list"
    );
    assert!(fx.s.pick_adjust_preset("photo"));
    let v = view(&fx.s);
    assert!(v["background"].is_null());
    assert!(
        format!("{:?}", v["steps"]).contains("remove_background"),
        "an ordinary row now"
    );
    assert!(
        regs(&fx.s, id).to_string().contains("remove_background"),
        "it always runs, kept"
    );
    assert!(fx.s.restore_original_adjustments());
    assert!(!regs(&fx.s, id).to_string().contains("remove_background"));
}

// ---- criterion 26: old values burn as before ---------------------------------------------------

#[test]
fn c26_a_document_with_dot_raster_or_a_curves_step_opens_with_its_values_and_burns_the_same_twice()
{
    for preset in ["dot_raster", "newspaper"] {
        let make = || {
            laser(Some(&golden("pen")), |d, id| {
                d.edit_image_adjustments(
                    id,
                    &curvyo_document_core::AdjustmentsWrite {
                        preset: Some(preset.to_owned()),
                        strength: Some(50),
                        ..curvyo_document_core::AdjustmentsWrite::default()
                    },
                )
                .unwrap();
            })
        };
        let mut a = make();
        let mut b = make();
        let v = view(&a.s);
        assert_eq!(pressed(&v), [preset], "the preset register keeps its value");
        assert_eq!(keys(&v).len(), 8, "its row is shown");
        assert_eq!(
            export(&mut a.s).unwrap(),
            export(&mut b.s).unwrap(),
            "{preset}: two openings burn the same bytes"
        );
        // A save and reopen changes nothing in what burns.
        let saved = a.s.pack("0.1.0").unwrap();
        let mut again = Session::open(8, &saved).unwrap();
        configure(&mut again, &a.page);
        assert_eq!(
            serde_json::to_value(doc(&again).shown_adjustments(picture_id(&again)).unwrap())
                .unwrap(),
            regs(&a.s, picture_id(&a.s))
        );
    }
}

// ---- criterion 27: a new picture ---------------------------------------------------------------

#[test]
fn c27_an_import_onto_a_laser_page_starts_on_laser_auto_in_one_undo_step() {
    for (name, kind, dither) in KINDS {
        let mut fx = laser(None, |_, _| {});
        let n = ulen(&mut fx.s);
        fx.s.import_begin(None);
        fx.s.import_add(&golden(name), "picture.png");
        assert_eq!(fx.s.import_finish(false).imported, 1, "{name}");
        assert_eq!(
            ulen(&mut fx.s),
            n + 1,
            "{name}: the import and its registers are one undo step"
        );
        let id = picture_id(&fx.s);
        select(&mut fx, id);
        let v = view(&fx.s);
        assert_eq!(pressed(&v), ["laser_auto"], "{name}");
        assert_eq!(v["strength"]["value"], 50, "{name}");
        assert_eq!(v["background"]["pressed"], false, "toggle off");
        assert_eq!(
            v["dither"]["dither"], dither,
            "{name}: the dither of the kind without a further click"
        );
        assert_eq!(
            v["derived"]["line"],
            format!("From preset Laser (auto) \u{b7} {kind}")
        );
        // Same registers as a pick of Laser (auto) writes on an Expert picture.
        let imported = regs(&fx.s, id);
        // `specs/cb8k` criterion 49: the import is the Laser (auto) start, so Restore is greyed;
        // after another pick Restore gives the import's registers exactly.
        assert!(!fx.s.restore_original_adjustments(), "greyed");
        assert!(fx.s.pick_adjust_preset("photo"));
        assert!(fx.s.add_adjust_step("crop"));
        assert!(fx.s.restore_original_adjustments());
        assert_eq!(
            regs(&fx.s, id),
            imported,
            "{name}: Restore equals the import"
        );
        assert!(fx.s.pick_adjust_preset("expert"));
        assert_eq!(pressed(&view(&fx.s)), ["expert"]);
        assert!(fx.s.pick_adjust_preset("laser_auto"));
        assert_eq!(
            regs(&fx.s, id),
            imported,
            "{name}: import equals a pick at Strength 50"
        );
        // The one undo step takes the picture away.
        while ulen(&mut fx.s) > n {
            let _ = fx.s.undo();
        }
        assert!(images(&fx.s).is_empty(), "{name}");
    }
}

#[test]
fn c27_an_import_onto_a_page_that_is_not_a_laser_page_starts_on_expert() {
    let mut s = Session::new(21);
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.import_begin(None);
    s.import_add(&golden("photo"), "photo.png");
    assert_eq!(s.import_finish(false).imported, 1);
    let id = picture_id(&s);
    let at = images(&s)[0].1;
    click(&mut s, Point::new(at.e + 1.0, at.f + 1.0));
    let _ = id;
    let v = view(&s);
    assert_eq!(
        pressed(&v),
        ["expert"],
        "a colour photo there never turns grey"
    );
    assert!(v["derived"].is_null());
}

#[test]
fn c27_duplicate_and_paste_of_an_existing_picture_keep_its_own_preset() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    assert!(fx.s.pick_adjust_preset("photo"));
    let _ = fx.s.duplicate_layer_target();
    let all = images(&fx.s);
    assert_eq!(all.len(), 2, "duplicated");
    let new = all[1].0;
    select(&mut fx, new);
    assert_eq!(
        pressed(&view(&fx.s)),
        ["photo"],
        "Duplicate carries its Preset, not Laser (auto)"
    );
}

#[test]
fn review_a_dither_pick_under_each_preset_is_written_and_shown() {
    // Customer review of #703 (2026-12-15): picking Stucki or Grey in the picture's Dither strip
    // must change the dither under Laser (auto) as under every other preset.
    for preset in ["laser_auto", "photo", "graphics", "expert"] {
        let mut fx = laser(Some(&golden("photo")), |_, _| {});
        assert!(fx.s.pick_adjust_preset(preset), "{preset}");
        for mode in ["stucki", "grey", "jarvis", "line_screen"] {
            let written = fx.s.set_picture_dither(mode);
            assert_eq!(
                view(&fx.s)["dither"]["dither"],
                mode,
                "{preset}: {mode} shown (written {written})"
            );
        }
    }
}

/// A laser page holding `bytes` as an 8 x 8 mm picture in no Image operation, picture selected:
/// the picture is at default adjustments (criterion 50) and the Select bar's Image press
/// assigns it (criterion 48).
fn loose_laser(bytes: &[u8]) -> Fx {
    let d = Document::new(1);
    let made = d
        .add_output_page(NewOutputPage {
            process: LASER,
            label: "Laser",
            profile: None,
            work_area: DocumentSize::from_mm(400.0, 300.0),
        })
        .unwrap();
    let page = d.pages().into_iter().find(|p| p.id == made.id).unwrap();
    let o = page.origin;
    d.add_images(&[NewImage {
        bytes: Arc::from(bytes),
        placement: Affine::new(8.0, 0.0, 0.0, 8.0, o.x + 20.0, o.y + 20.0),
        name: "Photo 1".to_owned(),
    }])
    .unwrap();
    let mut s = Session::open(7, &pack(&d, "cb8k-tester").unwrap()).unwrap();
    configure(&mut s, &page.id);
    s.wipe_history();
    let mut fx = Fx { s, page: page.id };
    select_picture(&mut fx);
    fx
}

// ---- criterion 48: the Select bar's Image press on a picture at default adjustments ------------

#[test]
fn c48_the_image_press_starts_a_default_picture_on_laser_auto_in_one_undo_step() {
    for (name, kind, dither) in KINDS {
        let mut fx = loose_laser(&golden(name));
        let n = ulen(&mut fx.s);
        assert!(
            fx.s.press_operation_kind("image", false).is_some(),
            "{name}: the picture enters an Image operation"
        );
        assert_eq!(
            ulen(&mut fx.s),
            n + 1,
            "{name}: the assignment and its registers are one undo step"
        );
        let id = picture_id(&fx.s);
        select(&mut fx, id);
        let v = view(&fx.s);
        assert_eq!(pressed(&v), ["laser_auto"], "{name}");
        assert_eq!(v["strength"]["value"], 50, "{name}");
        assert_eq!(
            v["dither"]["dither"], dither,
            "{name}: the dither of {kind}"
        );
        // One undo takes the assignment and the registers back together.
        let _ = fx.s.undo();
        assert_eq!(ulen(&mut fx.s), n, "{name}");
        assert_ne!(
            regs(&fx.s, id)["adjustments"]["preset"],
            "laser_auto",
            "{name}: the registers are back"
        );
    }
}

#[test]
fn c48_a_second_assignment_and_a_picture_away_from_default_keep_what_they_have() {
    // A second assignment writes nothing.
    let mut fx = loose_laser(&golden("photo"));
    assert!(fx.s.press_operation_kind("image", false).is_some());
    let id = picture_id(&fx.s);
    select(&mut fx, id);
    let first = regs(&fx.s, id);
    let n = ulen(&mut fx.s);
    let _ = fx.s.press_operation_kind("image", false);
    assert_eq!(regs(&fx.s, id), first, "assigned a second time: unchanged");
    assert_eq!(ulen(&mut fx.s), n, "and no step is written");

    // A picture with a step is not at default adjustments: its registers stay.
    let mut fx = loose_laser(&golden("photo"));
    assert!(fx.s.add_adjust_step("sharpen"));
    let id = picture_id(&fx.s);
    select(&mut fx, id);
    let before = regs(&fx.s, id)["adjustments"].clone();
    assert!(fx.s.press_operation_kind("image", false).is_some());
    assert_eq!(
        regs(&fx.s, id)["adjustments"],
        before,
        "a step keeps the registers"
    );

    // A stored dither is not default either.
    let mut fx = loose_laser(&golden("photo"));
    assert!(fx.s.set_picture_dither("stucki"));
    let id = picture_id(&fx.s);
    select(&mut fx, id);
    let before = regs(&fx.s, id)["adjustments"].clone();
    assert!(fx.s.press_operation_kind("image", false).is_some());
    assert_eq!(
        regs(&fx.s, id)["adjustments"],
        before,
        "a stored dither keeps the registers"
    );
}

// ---- criterion 49: Restore original goes to the Laser (auto) start --------------------------

#[test]
fn c49_restore_on_a_photo_with_steps_gives_the_laser_auto_start_dots_byte_for_byte() {
    let mut fx = laser(Some(&golden("photo")), |_, _| {});
    let id = picture_id(&fx.s);
    assert!(fx.s.pick_adjust_preset("photo"));
    assert!(fx.s.add_adjust_step("sharpen"));
    assert!(fx.s.add_adjust_step("crop"));
    let n = ulen(&mut fx.s);
    assert!(fx.s.restore_original_adjustments());
    assert_eq!(ulen(&mut fx.s), n + 1, "one undo step");
    assert_eq!(undo_name(&mut fx.s), "Restore original");
    assert!(
        !fx.s.restore_original_adjustments(),
        "a second press is greyed"
    );
    let restored = export(&mut fx.s);
    let regs_after = regs(&fx.s, id);
    assert_eq!(regs_after["adjustments"]["preset"], "laser_auto");
    assert_eq!(regs_after["adjustments"]["strength"], 50);
    assert_eq!(
        regs_after["adjustments"]["steps"].as_array().unwrap().len(),
        0,
        "the stack is empty"
    );
    // The Laser (auto) start of the same picture, reached by a pick on a fresh copy.
    let mut fresh = laser(Some(&golden("photo")), |_, _| {});
    assert!(fresh.s.pick_adjust_preset("laser_auto"));
    assert_eq!(
        restored,
        export(&mut fresh.s),
        "the dots after Restore are those of criterion 19, byte for byte"
    );
    let _ = fx.s.undo();
    assert_eq!(
        regs(&fx.s, id)["adjustments"]["steps"]
            .as_array()
            .unwrap()
            .len(),
        2,
        "undo brings the two steps back"
    );
    assert_eq!(regs(&fx.s, id)["adjustments"]["preset"], "photo");
}

// ---- criterion 48 amendment: a linked clone placed from a drawing page (customer 2026-12-16) ----

/// The customer's path: a colour picture imported onto a drawing page (Expert, Floyd-Steinberg),
/// brought to a laser page with Place on…, then the laser page activated and the clone selected.
/// Returns the session, the original and the clone.
fn placed_clone(name: &str) -> (Session, NodeId, NodeId) {
    placed_clone_after(name, |_| {})
}

/// [`placed_clone`] with `prep` run on the drawing page while the original is selected.
fn placed_clone_after(name: &str, prep: impl FnOnce(&mut Session)) -> (Session, NodeId, NodeId) {
    let mut s = Session::new(48);
    s.resize_viewport(1600.0, 1000.0);
    s.set_tool(Tool::Select);
    s.load_machine_profiles_json("[]");
    let drawing = s.active_page().id;
    let laser = s.add_page_of_kind(LASER, None).unwrap();
    assert!(s.activate_page(&drawing));
    s.import_begin(None);
    s.import_add(&golden(name), "picture.png");
    assert_eq!(s.import_finish(false).imported, 1);
    let original = picture_id(&s);
    assert_eq!(
        doc(&s)
            .shown_adjustments(original)
            .unwrap()
            .adjustments
            .preset,
        None,
        "{name}: a drawing-page import starts on Expert"
    );
    prep(&mut s);
    assert!(s.place_on(&laser), "{name}: Place on… the laser page");
    let clone = doc(&s)
        .read_objects()
        .objects
        .iter()
        .find_map(|o| match o {
            ObjectSnapshot::Clone(c) => Some(c.id()),
            _ => None,
        })
        .expect("a linked clone");
    assert!(s.activate_page(&laser));
    assert!(s.select_output_items(&[clone]));
    s.wipe_history();
    (s, original, clone)
}

#[test]
fn c48_a_placed_clone_entering_an_image_operation_starts_on_laser_auto_as_its_own_set() {
    for (name, kind, dither) in KINDS {
        let (mut s, original, clone) = placed_clone(name);
        let n = ulen(&mut s);
        assert!(
            s.press_operation_kind("image", false).is_some(),
            "{name}: the clone enters an Image operation"
        );
        assert_eq!(ulen(&mut s), n + 1, "{name}: one undo step");
        assert!(s.select_output_items(&[clone]));
        let v = view(&s);
        assert_eq!(pressed(&v), ["laser_auto"], "{name}");
        assert_eq!(v["strength"]["value"], 50, "{name}");
        assert_eq!(
            v["dither"]["dither"], dither,
            "{name}: the dither of {kind}"
        );
        assert!(
            v["changed"].is_null(),
            "{name}: nothing hidden differs, Advanced stays folded: {}",
            v["changed"]
        );
        assert_eq!(v["clone_row"], "own", "{name}: the row reads Own");
        let d = doc(&s);
        assert_eq!(
            d.shown_adjustments(original).unwrap().adjustments.preset,
            None,
            "{name}: the drawing-page original stays Expert"
        );
        assert!(
            d.shown_adjustments(original)
                .unwrap()
                .adjustments
                .dither
                .is_none()
        );
        // One undo takes the assignment and the clone's own set back together.
        let _ = s.undo();
        assert_eq!(ulen(&mut s), n, "{name}");
        let back = doc(&s).shown_adjustments(clone).unwrap();
        assert_eq!(
            serde_json::to_value(back.owner).unwrap(),
            "CloneFollowing",
            "{name}: the clone follows its original again"
        );
        assert_eq!(back.adjustments.preset, None, "{name}");
    }
}

#[test]
fn c48_a_clone_already_assigned_or_with_its_own_set_keeps_what_it_shows() {
    // A second assignment of a clone writes nothing: back on Original's, it stays there.
    let (mut s, _, clone) = placed_clone("photo");
    assert!(s.press_operation_kind("image", false).is_some());
    assert!(s.select_output_items(&[clone]));
    assert!(s.follow_original_adjustments(), "Original's");
    let first = regs(&s, clone);
    assert_eq!(first["owner"], "CloneFollowing");
    assert!(s.select_output_items(&[clone]));
    assert!(
        s.press_operation_kind("image", true).is_some(),
        "a second Image operation"
    );
    assert_eq!(regs(&s, clone), first, "assigned a second time: unchanged");

    // A clone that follows an original away from default keeps following it.
    let (mut s, original, clone) = placed_clone_after("photo", |s| {
        assert!(s.set_picture_dither("stucki"), "the original gets a dither");
    });
    let before = regs(&s, clone);
    assert!(s.press_operation_kind("image", false).is_some());
    assert_eq!(regs(&s, clone), before, "the clone keeps following");
    assert_eq!(
        doc(&s)
            .shown_adjustments(original)
            .unwrap()
            .adjustments
            .dither
            .unwrap()
            .mode,
        "stucki"
    );

    // A clone with its own set (Own pressed) is not touched either.
    let (mut s, _, clone) = placed_clone("photo");
    assert!(s.own_adjustments());
    let before = regs(&s, clone);
    assert!(s.press_operation_kind("image", false).is_some());
    assert_eq!(regs(&s, clone), before, "a clone with its own set keeps it");
}
