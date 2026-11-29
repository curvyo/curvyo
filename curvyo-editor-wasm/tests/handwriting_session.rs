//! Handwriting to text through the session (`specs/0158-pen-display` slice 6 criteria 2, 4, 8 to
//! 12, 14, 15, 19): fixture strokes replayed as pen samples, read natively by the shipped
//! recogniser the pool runs.

#![allow(
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::assert_is_empty,
    missing_docs
)]

#[path = "handwriting/fixtures.rs"]
#[allow(dead_code)]
mod fixtures;
#[path = "handwriting/read.rs"]
#[allow(dead_code)]
mod read;

use curvyo_document_core::{Direction, Document, FontKind, Length, ObjectSnapshot, pack, unpack};
use curvyo_editor_wasm::{Session, Tool, read_crops, read_crops_wire};
use curvyo_ui_core::FontBlock;
use vectrace::ocr::OcrModel;

/// One pen record at document `at` (mm): contact (`phase` 1) or hover (0), pressure 0.5.
fn record(s: &Session, at: (f64, f64), phase: f64, time: f64) -> Vec<f64> {
    let o = s.screen_to_document(0.0, 0.0);
    let k = s.screen_to_document(1.0, 0.0).x - o.x;
    vec![
        (at.0 - o.x) / k,
        (at.1 - o.y) / k,
        0.5,
        f64::NAN,
        f64::NAN,
        0.0,
        phase,
        0.0,
        time,
    ]
}

/// Writes `case`'s strokes from `t0` ms; the time of the last lift.
fn write(s: &mut Session, case: &fixtures::Case, t0: f64) -> f64 {
    let mut last = t0;
    for stroke in &case.strokes {
        let mut flat: Vec<f64> = Vec::new();
        for &[x, y, t] in stroke {
            flat.extend(record(s, (x, y), 1.0, t0 + t));
        }
        let &[x, y, t] = stroke.last().unwrap();
        last = t0 + t + 5.0;
        flat.extend(record(s, (x, y), 0.0, last));
        s.pen_frame(last);
        s.pen_samples(&flat);
    }
    last
}

/// The included faces of `frontend/public/fonts/index.json`.
fn included() -> Vec<(String, String, String, u32, FontKind)> {
    let index: serde_json::Value = serde_json::from_slice(
        &std::fs::read(fixtures::root().join("frontend/public/fonts/index.json")).unwrap(),
    )
    .unwrap();
    index["faces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let kind = if f["kind"] == "single_line" {
                FontKind::SingleLine
            } else {
                FontKind::Outline
            };
            let text = |k: &str| f[k].as_str().unwrap().to_owned();
            (text("file"), text("family"), text("style"), 0, kind)
        })
        .collect()
}

/// A session in the Handwriting mode with every font it asks for.
fn writing() -> Session {
    let mut s = Session::open(81, &pack(&Document::new(80), "t").unwrap()).unwrap();
    let _ = s.draw_list();
    s.set_font_list_with_kinds(FontBlock::Included, included(), Vec::new());
    for file in s.wanted_font_files() {
        let bytes =
            std::fs::read(fixtures::root().join("frontend/public/fonts").join(&file)).unwrap();
        assert!(s.add_font_file(&file, &bytes), "{file} loads");
    }
    s.set_tool(Tool::Pencil);
    s.set_pencil_max(Length::from_mm(0.5));
    s.set_pencil_write(true);
    s.set_handwriting_edits(true);
    s
}

fn case(text: &str) -> fixtures::Case {
    let all = fixtures::load_all();
    let face = all.iter().find(|f| f.face == "Hershey Sans 1").unwrap();
    face.cases.iter().find(|c| c.text == text).unwrap().clone()
}

fn objects(s: &Session) -> Vec<ObjectSnapshot> {
    let d = unpack(7, &s.pack("t").unwrap()).unwrap();
    d.object_ids()
        .into_iter()
        .filter_map(|id| d.object(id))
        .collect()
}

/// Reads the running job natively as a pool worker does; its id and the reads.
fn read_job(s: &mut Session, model: &OcrModel) -> (u32, String) {
    let (id, json, samples) = s.handwriting_job().unwrap();
    let crops = read_crops_wire(&json, &samples).unwrap();
    (id, read_crops(model, &crops, &mut |_| {}).unwrap())
}

#[test]
fn c4_the_ring_shows_from_half_a_second_and_the_job_starts_at_the_pause() {
    let mut s = writing();
    let lift = write(&mut s, &case("Haus"), 1000.0);
    assert!(s.handwriting_waiting());
    s.pen_frame(lift + 490.0);
    assert_eq!(s.handwriting_ring(), None);
    s.pen_frame(lift + 500.0);
    assert_eq!(s.handwriting_ring(), Some(0.0));
    s.pen_frame(lift + 1490.0);
    assert!(!s.handwriting_busy());
    s.pen_frame(lift + 1500.0);
    assert!(s.handwriting_busy(), "the conversion starts at 1.5 s");
    assert!(
        !s.handwriting_has_ink(),
        "the set empties when the job starts"
    );
}

#[test]
fn c2_ink_is_round_uniform_at_max_and_ordinary_pencil_strokes() {
    let mut s = writing();
    write(&mut s, &case("Haus"), 1000.0);
    let all = objects(&s);
    assert!(!all.is_empty());
    for o in &all {
        let ObjectSnapshot::Path(p) = o else {
            panic!("a path, got {o:?}");
        };
        assert_eq!(p.style.stroke.width, Length::from_mm(0.5));
        assert!(p.width_points.is_empty(), "no width profile");
    }
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Pencil stroke")
    );
}

#[test]
fn c9_c10_c11_a_word_becomes_one_text_in_one_step_where_it_was_written() {
    let model = read::model();
    let mut s = writing();
    let c = case("Garten");
    let strokes = c.strokes.len();
    write(&mut s, &c, 1000.0);
    assert!(s.handwriting_convert());
    let (id, reads) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &reads));
    let all = objects(&s);
    assert_eq!(all.len(), 1, "the {strokes} strokes went, one text came");
    let ObjectSnapshot::Text(t) = &all[0] else {
        panic!("a text");
    };
    assert_eq!(t.string, "Garten");
    let h = fixtures::WRITTEN_H_MM;
    assert!((t.size.as_mm() - h).abs() <= 0.25 * h, "size {:?}", t.size);
    let ink_left = c
        .strokes
        .iter()
        .flatten()
        .map(|p| p[0])
        .fold(f64::INFINITY, f64::min);
    let origin = t
        .placement
        .apply_point(curvyo_document_core::Point::new(0.0, 0.0));
    assert!((origin.y - 20.0).abs() <= 0.15 * h, "baseline {}", origin.y);
    assert!(
        (origin.x - ink_left).abs() <= 0.1 * h,
        "left {} vs {ink_left}",
        origin.x
    );
    assert_eq!(
        s.history_target_name(Direction::Undo).as_deref(),
        Some("Handwriting to text")
    );
    assert_eq!(
        s.tool(),
        Tool::Text,
        "the main window edits the text at once"
    );
    assert!(s.finish_text_edit());
    assert_eq!(
        s.tool(),
        Tool::Pencil,
        "the end of the edit returns to the mode"
    );
    assert!(s.pencil_write());
}

#[test]
fn c11_in_the_pen_window_the_text_is_selected_only() {
    let model = read::model();
    let mut s = writing();
    s.set_handwriting_edits(false);
    write(&mut s, &case("Garten"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, reads) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &reads));
    assert_eq!(s.tool(), Tool::Pencil);
    assert_eq!(s.selected_object_count(), 1);
}

#[test]
fn c12_undo_gives_the_strokes_back_as_disarmed_ink_and_a_new_stroke_arms_it() {
    let model = read::model();
    let mut s = writing();
    let c = case("Haus");
    let lift = write(&mut s, &c, 1000.0);
    assert!(s.handwriting_convert());
    let (id, reads) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &reads));
    let _ = s.undo();
    assert_eq!(s.tool(), Tool::Pencil, "the edit ended, back to the mode");
    assert_eq!(objects(&s).len(), c.strokes.len(), "the strokes are back");
    assert!(s.handwriting_has_ink());
    s.pen_frame(lift + 6000.0);
    assert!(!s.handwriting_busy(), "nothing is read again by itself");
    // A stroke more arms the trigger for the whole set.
    let dot = fixtures::Case {
        strokes: vec![vec![[40.0, 20.0, 0.0], [41.0, 20.0, 10.0]]],
        ..c.clone()
    };
    let lift = write(&mut s, &dot, lift + 7000.0);
    s.pen_frame(lift + 1500.0);
    assert!(s.handwriting_busy());
    let (_, json, _) = s.handwriting_job().unwrap();
    assert_eq!(
        json.matches("\"quad\"").count(),
        1,
        "one line, the whole set"
    );
}

#[test]
fn c8_a_stroke_undone_during_the_job_drops_the_result() {
    let model = read::model();
    let mut s = writing();
    write(&mut s, &case("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, reads) = read_job(&mut s, &model);
    let before = objects(&s).len();
    let _ = s.undo();
    assert!(
        !s.handwriting_result(id, &reads),
        "discarded without a text"
    );
    assert_eq!(objects(&s).len(), before - 1);
    assert!(s.take_handwriting_notice().is_none());
    assert!(!s.handwriting_busy());
}

#[test]
fn c14_c15_an_unreadable_result_or_a_failed_reader_writes_nothing_and_says_so() {
    let mut s = writing();
    write(&mut s, &case("Haus"), 1000.0);
    let n = objects(&s).len();
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    assert!(!s.handwriting_result(id, "[null]"));
    assert_eq!(objects(&s).len(), n, "the strokes stay");
    assert_eq!(
        s.take_handwriting_notice(),
        Some((
            "Could not read the handwriting. The strokes stay as drawn.",
            false
        ))
    );
    assert!(!s.handwriting_has_ink(), "released");
    write(&mut s, &case("Haus"), 9000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    s.handwriting_failed(id);
    assert_eq!(
        s.take_handwriting_notice(),
        Some((
            "The handwriting reader did not start. The strokes stay as drawn.",
            true
        ))
    );
    assert!(!s.handwriting_busy());
}

#[test]
fn c14_an_unsure_line_is_not_read() {
    let mut s = writing();
    write(&mut s, &case("Haus"), 1000.0);
    assert!(s.handwriting_convert());
    let (id, _, _) = s.handwriting_job().unwrap();
    let unsure = r#"[{"quad":[[0,0],[1,0],[1,1],[0,1]],"text":"Hxus","confidence":[0.4,0.4,0.4,0.4],"positions":[]}]"#;
    assert!(!s.handwriting_result(id, unsure));
}

#[test]
fn c4_escape_or_another_tool_releases_the_ink() {
    let mut s = writing();
    write(&mut s, &case("Haus"), 1000.0);
    assert!(s.handwriting_has_ink());
    let _ = s.escape();
    assert!(!s.handwriting_has_ink());
    let n = objects(&s).len();
    assert!(n > 0, "the strokes stay");
    write(&mut s, &case("Haus"), 9000.0);
    s.set_tool(Tool::Select);
    assert!(!s.pencil_write() && !s.handwriting_has_ink());
}

#[test]
fn c2_with_the_mode_off_a_stroke_is_no_ink() {
    let mut s = writing();
    s.set_pencil_write(false);
    write(&mut s, &case("Haus"), 1000.0);
    assert!(!s.handwriting_waiting());
    assert!(!s.handwriting_convert());
}

#[test]
fn c3_the_guide_is_the_lines_baseline_and_cap_line() {
    let mut s = writing();
    write(&mut s, &case("Einkauf\nMilch und Brot"), 1000.0);
    let guides = s.handwriting_guides();
    assert_eq!(guides.len(), 2, "two lines, two guides");
    let [b0, _, c0, _] = guides[0];
    assert!((b0.y - c0.y - fixtures::WRITTEN_H_MM).abs() < 0.6 * fixtures::WRITTEN_H_MM);
}

#[test]
fn c1_c11_the_text_tool_in_the_handwriting_mode_writes_ink_and_edits_the_result() {
    let model = read::model();
    let mut s = writing();
    s.set_tool(Tool::Text);
    assert!(!s.pencil_write(), "a tool change leaves the mode");
    s.set_pencil_write(true);
    assert!(s.pencil_feeds());
    write(&mut s, &case("Garten"), 1000.0);
    assert!(s.handwriting_has_ink());
    assert!(s.handwriting_convert());
    let (id, reads) = read_job(&mut s, &model);
    assert!(s.handwriting_result(id, &reads));
    assert!(s.text_editing(), "edit mode at once");
    assert!(!s.pencil_feeds(), "the keyboard edits the text");
    // A pen-down beside the text ends the edit and writes ink in the same press.
    write(&mut s, &case("Haus"), 9000.0);
    assert!(!s.text_editing());
    assert_eq!(s.tool(), Tool::Text);
    assert!(s.handwriting_has_ink());
}

#[test]
fn c4_enter_on_the_canvas_converts_the_waiting_ink() {
    let mut s = writing();
    s.set_tool(Tool::Text);
    s.set_pencil_write(true);
    write(&mut s, &case("Haus"), 1000.0);
    let _ = s.key_down(curvyo_editor_wasm::KeyInput {
        key: "Enter",
        ..curvyo_editor_wasm::KeyInput::default()
    });
    assert!(s.handwriting_busy());
}
