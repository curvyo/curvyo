//! `specs/qg91-machine-heads` slice 1 in a laser page: the Machines tab's Heads section, the
//! page's Head pick, the limit that follows it and the job file (criteria 1 to 12).

use curvyo_document_core::NodeId;
use serde_json::{Value, json};

use super::{cut, laser_with_square, undo_label, view};
use crate::session::Session;

/// A laser page with a square, a Cut at 24,000 mm/min, and the maker's machine "Ortur LM3"
/// (24,000 mm/min) with the three heads of criterion 3, the page on it.
pub(super) fn lm3() -> (Session, NodeId, String, NodeId) {
    let (mut s, square) = laser_with_square();
    let op = cut(&mut s, &[square]);
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    assert_eq!(s.set_machine_value(&id, "max_feed", "24000", 2), Ok(None));
    for (n, (name, power, feed)) in [
        ("LU3-40A 40 W", "40", "18000"),
        ("LU3-40A 20 W", "20", "18000"),
        ("Laser 10 W", "10", ""),
    ]
    .into_iter()
    .enumerate()
    {
        let seed = u8::try_from(n).unwrap() + 40;
        assert!(s.add_machine_head(&id, [seed; 16], 3));
        for (field, text) in [("name", name), ("power", power), ("feed", feed)] {
            let key = format!("head.{n}.{field}");
            assert_eq!(s.set_machine_value(&id, &key, text, 4), Ok(None), "{key}");
        }
    }
    assert!(s.pick_output_profile(&id));
    s.edit_operation_setting(op, "main", "speed", 24_000.0)
        .unwrap();
    (s, op, id, square)
}

fn row(s: &Session, id: &str) -> Value {
    let view = serde_json::to_value(s.machines_view()).unwrap();
    view["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["rows"].as_array().unwrap().clone())
        .find(|row| row["id"] == id)
        .unwrap()
}

pub(super) fn picker(s: &Session) -> Value {
    serde_json::from_str::<Value>(&s.machine_picker_json()).unwrap()["heads"].clone()
}

/// The text of the speed check of the output group, if one stands.
fn speed_check(s: &Session) -> Option<String> {
    view(s)["checks"]
        .as_array()?
        .iter()
        .filter_map(|check| check["text"].as_str())
        .find(|text| text.contains("the machine's maximum"))
        .map(str::to_owned)
}

fn job_seconds(s: &Session) -> f64 {
    s.settled_job().unwrap().0.timeline.total_s()
}

/// Criterion 1: an own laser machine has a Heads section, empty at first, a built-in none; the
/// page of a machine without heads has no Head pick.
#[test]
fn c1_a_new_machine_has_an_empty_heads_section_and_no_pick() {
    let (mut s, _) = laser_with_square();
    assert!(
        row(&s, "generic-laser").get("heads").is_none(),
        "a built-in has none"
    );
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    let heads = row(&s, &id)["heads"].clone();
    assert_eq!(heads["rows"], json!([]));
    assert_eq!(heads["machine_feed"], "6000");
    assert!(s.pick_output_profile(&id));
    assert!(picker(&s).is_null());
}

/// Criteria 2, 3, 7: Add head appends "Head n" with empty numbers as one step; the fields take
/// their ranges with the chip text; power is kept as entered.
#[test]
fn c2_c3_c7_heads_are_added_and_edited_with_their_ranges() {
    let (mut s, _) = laser_with_square();
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    let steps = s.undo_len();
    assert!(s.add_machine_head(&id, [41; 16], 2));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_label(&mut s), "Add head");
    let first = row(&s, &id)["heads"]["rows"][0].clone();
    assert_eq!(first["name"], "Head 1");
    assert_eq!(
        (first["power"].as_str(), first["max_feed"].as_str()),
        (Some(""), Some(""))
    );
    assert!(s.add_machine_head(&id, [42; 16], 3));
    assert_eq!(row(&s, &id)["heads"]["rows"][1]["name"], "Head 2");

    let set = |s: &mut Session, field: &str, text: &str| {
        s.set_machine_value(&id, &format!("head.0.{field}"), text, 5)
    };
    assert_eq!(set(&mut s, "name", "LU3-40A 40 W"), Ok(None));
    assert_eq!(undo_label(&mut s), "Rename head");
    assert_eq!(set(&mut s, "power", "40.0"), Ok(None));
    assert_eq!(undo_label(&mut s), "Edit head");
    assert_eq!(row(&s, &id)["heads"]["rows"][0]["power"], "40");
    assert_eq!(set(&mut s, "power", "0.1"), Ok(None));
    assert_eq!(row(&s, &id)["heads"]["rows"][0]["power"], "0.1");
    assert_eq!(
        set(&mut s, "feed", "24,000"),
        Ok(None),
        "a higher feed is kept"
    );
    for (field, text, chip) in [
        ("name", "  ", "Enter a name of 1 to 60 characters."),
        (
            "name",
            &"x".repeat(61),
            "Enter a name of 1 to 60 characters.",
        ),
        ("power", "0", "Power is 0.1 to 1,000 W."),
        ("power", "1000.1", "Power is 0.1 to 1,000 W."),
        ("power", "forty", "Power is 0.1 to 1,000 W."),
        ("feed", "0", "Max feed is 1 to 24,000 mm/min."),
        ("feed", "30000", "Max feed is 1 to 24,000 mm/min."),
    ] {
        assert_eq!(
            set(&mut s, field, text),
            Err(chip.to_owned()),
            "{field} {text}"
        );
    }
    assert_eq!(
        row(&s, &id)["heads"]["rows"][0]["power"],
        "0.1",
        "a refusal changes nothing"
    );
    assert_eq!(set(&mut s, "power", ""), Ok(None), "empty is unknown");
    assert_eq!(row(&s, &id)["heads"]["rows"][0]["power"], "");
    assert_eq!(set(&mut s, "feed", ""), Ok(None));
    assert_eq!(row(&s, &id)["heads"]["rows"][0]["max_feed"], "");
}

/// Criterion 3: the three heads show on the page's Machine group, the first active; the rows say
/// what each head sets and never the machine's own feed.
#[test]
fn c3_the_page_lists_the_heads_with_their_details() {
    let (s, ..) = lm3();
    let pick = picker(&s);
    assert_eq!(pick["name"], "LU3-40A 40 W");
    let rows = pick["rows"].as_array().unwrap();
    let details: Vec<&str> = rows.iter().map(|r| r["detail"].as_str().unwrap()).collect();
    assert_eq!(
        details,
        ["40 W · 18,000 mm/min", "20 W · 18,000 mm/min", "10 W"]
    );
    assert_eq!(rows.iter().filter(|r| r["chosen"] == true).count(), 1);
    assert_eq!(rows[0]["chosen"], true);
}

/// Criteria 4, 5, 6: the speed check fires against the active head's limit, the estimate follows
/// the pick, and the pick is one undo step "Change head".
#[test]
fn c4_c5_c6_the_limit_and_the_estimate_follow_the_picked_head() {
    let (mut s, ..) = lm3();
    let text = speed_check(&s).expect("24,000 is above the 40 W head's 18,000");
    assert!(text.contains("18,000"), "{text}");
    assert!(
        super::rows(&s)
            .to_string()
            .contains("Speed 24000 is above this machine's 18000 mm/min."),
        "the row's own warning quotes the head's limit"
    );
    let slow = job_seconds(&s);
    let ten = picker(&s)["rows"][2]["id"].as_str().unwrap().to_owned();
    let steps = s.undo_len();
    assert!(s.pick_machine_head(&ten));
    assert_eq!(s.undo_len(), steps + 1);
    assert_eq!(undo_label(&mut s), "Change head");
    assert_eq!(
        speed_check(&s),
        None,
        "no feed on the head: the machine's 24,000"
    );
    assert!(
        job_seconds(&s) < slow,
        "the 24,000 run is quicker than the 18,000 one"
    );
    assert!(
        !s.pick_machine_head(&ten),
        "the same head again changes nothing"
    );
    assert!(
        !s.pick_machine_head("gone"),
        "an unknown head changes nothing"
    );
    s.undo();
    assert_eq!(picker(&s)["name"], "LU3-40A 40 W");
    assert!(
        (job_seconds(&s) - slow).abs() < 1e-9,
        "undo brings the estimate back"
    );
    assert!(speed_check(&s).is_some());
}

/// Criterion 12: a machine without heads exports what it exported before; with a head the feed
/// words above its limit and the frame feed are written at the limit; no head name or watts.
#[test]
fn c12_the_job_file_follows_the_limit_and_names_no_head() {
    let (mut s, ..) = lm3();
    let with = String::from_utf8(s.export_job("").unwrap().bytes).unwrap();
    assert!(
        with.contains("F18000") && !with.contains("F24000"),
        "{with}"
    );
    assert!(!with.contains("LU3") && !with.contains("40 W"), "{with}");
    assert!(with.contains("; Machine: Generic laser copy"), "{with}");
    let ten = picker(&s)["rows"][2]["id"].as_str().unwrap().to_owned();
    assert!(s.pick_machine_head(&ten));
    let without_limit = String::from_utf8(s.export_job("").unwrap().bytes).unwrap();
    assert!(without_limit.contains("F24000"), "the machine's own limit");

    // Today's bytes: the same page on a machine with no heads is byte-identical to the file of
    // the page with the heads removed.
    let (mut plain, ..) = lm3();
    let id = s_active_machine(&plain);
    for _ in 0..3 {
        assert!(plain.set_machine_value(&id, "head.0.delete", "", 9).is_ok());
    }
    assert!(plain.follow_machine());
    let none = String::from_utf8(plain.export_job("").unwrap().bytes).unwrap();
    assert!(none.contains("F24000"));
    assert_eq!(
        none, without_limit,
        "no heads and a head without a feed write the same file"
    );
}

pub(super) fn s_active_machine(s: &Session) -> String {
    serde_json::from_str::<Value>(&s.machine_picker_json()).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Criterion 8: deleting a head offers the pages an update; Update takes the first remaining
/// head for a page whose pick went, Keep leaves the page its copy and "Differs from profile".
#[test]
fn c8_a_deleted_head_reaches_the_page_by_update_or_not_at_all() {
    let (mut s, _, id, _) = lm3();
    let second = picker(&s)["rows"][1]["id"].as_str().unwrap().to_owned();
    assert!(s.pick_machine_head(&second));
    assert_eq!(s.set_machine_value(&id, "head.1.delete", "", 9), Ok(None));
    assert_eq!(undo_label(&mut s), "Delete head");
    assert!(s.machines_view().follow.is_some(), "the offer");
    assert_eq!(
        picker(&s)["rows"].as_array().unwrap().len(),
        3,
        "the page keeps its copy"
    );
    assert_eq!(s.machine_picker_view().unwrap()["state"], "differs");
    assert_eq!(picker(&s)["name"], "LU3-40A 20 W");

    assert!(s.follow_machine());
    assert_eq!(picker(&s)["rows"].as_array().unwrap().len(), 2);
    assert_eq!(
        picker(&s)["name"],
        "LU3-40A 40 W",
        "the pick went: the first head"
    );

    // Keep: the page keeps its copy.
    assert_eq!(s.set_machine_value(&id, "head.1.delete", "", 10), Ok(None));
    s.keep_machine_pages();
    assert_eq!(picker(&s)["rows"].as_array().unwrap().len(), 2);
    assert_eq!(s.machine_picker_view().unwrap()["state"], "differs");

    // Update keeps a pick that is still there; the last head's deletion returns to no heads.
    assert!(s.reset_output_profile());
    assert_eq!(picker(&s)["rows"].as_array().unwrap().len(), 1);
    assert_eq!(s.set_machine_value(&id, "head.0.delete", "", 11), Ok(None));
    assert!(s.follow_machine());
    assert!(picker(&s).is_null(), "no heads: today's behaviour");
    assert!(speed_check(&s).is_none());
}

/// Criterion 10: the project keeps its heads and the pick through a save and an open.
#[test]
fn c10_the_heads_and_the_pick_survive_save_and_open() {
    let (mut s, ..) = lm3();
    let third = picker(&s)["rows"][2]["id"].as_str().unwrap().to_owned();
    assert!(s.pick_machine_head(&third));
    let page = s.active_page().id.clone();
    let bytes = s.pack_for_save().unwrap();
    let mut opened = Session::open(7, &bytes).unwrap();
    assert!(opened.activate_page(&page));
    let pick = picker(&opened);
    assert_eq!(pick["name"], "Laser 10 W");
    assert_eq!(pick["rows"].as_array().unwrap().len(), 3);
    assert_eq!(pick["rows"][0]["detail"], "40 W · 18,000 mm/min");
}

/// Criteria 2, 8: a head's add, edit and delete are each one undo step that the library takes
/// back (the record text carries the heads).
#[test]
fn c2_c8_a_head_edit_undoes_and_redoes_with_the_record() {
    let (mut s, _) = laser_with_square();
    let id = s.duplicate_machine("generic-laser", [5; 16], 1).unwrap();
    let heads = |s: &Session| row(s, &id)["heads"]["rows"].clone();
    assert!(s.add_machine_head(&id, [41; 16], 2));
    s.undo();
    assert_eq!(heads(&s), json!([]), "Add head is undone");
    s.redo();
    assert_eq!(heads(&s)[0]["name"], "Head 1");
    assert_eq!(s.set_machine_value(&id, "head.0.power", "40", 3), Ok(None));
    s.undo();
    assert_eq!(heads(&s)[0]["power"], "", "Edit head is undone");
    s.redo();
    assert_eq!(heads(&s)[0]["power"], "40");
    assert_eq!(s.set_machine_value(&id, "head.0.delete", "", 4), Ok(None));
    assert_eq!(heads(&s), json!([]));
    s.undo();
    assert_eq!(heads(&s)[0]["power"], "40", "Delete head is undone");
    let writes: Value = serde_json::from_str(&s.take_machine_writes_json()).unwrap();
    let text = writes
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find_map(|w| w["text"].as_str())
        .unwrap();
    assert!(
        text.contains("\"format_version\": 11") && text.contains("\"heads\""),
        "{text}"
    );
}
