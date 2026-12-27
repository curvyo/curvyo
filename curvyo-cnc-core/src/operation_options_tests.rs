use super::*;
use crate::tools::ToolKind;

#[test]
fn settings_read_back_and_damage_reads_as_the_defaults() {
    let tools = vec![Tool::default_with_id("a"), Tool::default_with_id("b")];
    let mut s = OperationSettings::new(OpKind::Profile, &tools[1], 10.0);
    s.side = Side::Inside;
    s.feed = FeedMmMin::new(600.0);
    let read = |o: &Map<String, Value>, t: &Map<String, Value>| {
        OperationSettings::read(OpKind::Profile, o, t, &tools, 10.0)
    };
    assert_eq!(read(&s.options(), &s.settings()), (s.clone(), 0));
    let mut options = s.options();
    options.insert("depth_mm".into(), Value::from(25.0));
    options.insert("tool".into(), Value::from("gone"));
    let (got, damaged) = read(&options, &Map::new());
    assert_eq!(
        (got.depth.get(), got.tool.as_str(), damaged),
        (10.0, "a", 2)
    );
    assert_eq!(
        s.edit("depth_mm", "11", &tools, 10.0),
        Err("Depth is 0.1 to 10.0 mm.".to_owned())
    );
    assert_eq!(s.edit("feed_mm_min", "", &tools, 10.0).unwrap().feed, None);
}

#[test]
fn c49_c52_c54_tabs_and_v_carve_numbers_keep_their_ranges() {
    let tools = vec![
        Tool::default_with_id("a"),
        Tool::new_of(ToolKind::VBit, "v"),
    ];
    let profile = OperationSettings::new(OpKind::Profile, &tools[0], 50.0);
    assert_eq!(
        (
            profile.tab_count.get(),
            profile.tab_width.get(),
            profile.tab_height.get(),
            profile.tab_skip_inner
        ),
        (0, 5.0, 1.5, false)
    );
    assert_eq!(
        profile.edit("tab_height_mm", "11", &tools, 50.0),
        Err("Height is 0.1 to 10.0 mm.".to_owned())
    );
    assert_eq!(
        profile.edit("tab_count", "21", &tools, 50.0),
        Err("Count is 0 to 20.".to_owned())
    );
    // A V-bit only On the line; leaving the line takes the first tool the side takes.
    assert_eq!(profile.edit("tool", "v", &tools, 50.0), Err(String::new()));
    let on_line = profile.edit("side", "on_line", &tools, 50.0).unwrap();
    let on_line = on_line.edit("tool", "v", &tools, 50.0).unwrap();
    assert_eq!(
        on_line.edit("side", "inside", &tools, 50.0).unwrap().tool,
        "a"
    );
    // A shallower Depth takes the tab height down with it.
    let shallow = profile.edit("depth_mm", "1", &tools, 50.0).unwrap();
    assert_eq!(shallow.tab_height.get(), 1.0);
    let carve = OperationSettings::new(OpKind::VCarve, &tools[1], 50.0);
    assert_eq!((carve.depth.get(), carve.tool.as_str()), (3.0, "v"));
    assert_eq!(carve.options().get("max_depth_mm"), Some(&Value::from(3.0)));
    assert!(carve.options().get("direction").is_none());
    assert_eq!(
        carve.edit("depth_mm", "2", &tools, 50.0),
        Err(String::new())
    );
    assert_eq!(carve.edit("tool", "a", &tools, 50.0), Err(String::new()));
    // Damage: Height above Depth reads as the default.
    let mut o = profile.options();
    o.insert("tab_height_mm".into(), Value::from(12.0));
    o.insert("tab_count".into(), Value::from(4));
    let (p, bad) = OperationSettings::read(OpKind::Profile, &o, &Map::new(), &tools, 50.0);
    assert_eq!((p.tab_height.get(), p.tab_count.get(), bad), (1.5, 4, 1));
    let (c, bad) =
        OperationSettings::read(OpKind::VCarve, &carve.options(), &Map::new(), &tools, 50.0);
    assert_eq!((c, bad), (carve, 0));
}

#[test]
fn passes_are_counted_in_micrometres() {
    let mut tool = Tool::default_with_id("t");
    tool.step_down = crate::units::StepDown::new(0.1).unwrap();
    let mut s = OperationSettings::new(OpKind::Profile, &tool, 10.0);
    s.depth = Depth::new(1.1).unwrap();
    assert_eq!(s.passes(&tool), 11);
    tool.step_down = crate::units::StepDown::new(3.0).unwrap();
    s.depth = Depth::new(10.0).unwrap();
    assert_eq!(s.passes(&tool), 4);
}

#[test]
fn c36_c37_pocket_and_drill_numbers_keep_their_ranges() {
    let tools = vec![
        Tool::default_with_id("a"),
        Tool::new_of(ToolKind::Drill, "d"),
    ];
    let pocket = OperationSettings::new(OpKind::Pocket, &tools[0], 50.0);
    assert_eq!(
        (pocket.depth.get(), pocket.pocket.step_over.get()),
        (3.0, 40.0)
    );
    assert_eq!(
        pocket.edit("step_over_pct", "95", &tools, 50.0),
        Err("Step-over is 10 to 90 %.".to_owned())
    );
    assert_eq!(pocket.edit("tool", "d", &tools, 50.0), Err(String::new()));
    assert_eq!(
        pocket.edit("peck_mm", "1", &tools, 50.0),
        Err(String::new())
    );
    let drill = OperationSettings::new(OpKind::Drill, &tools[1], 50.0);
    assert_eq!(drill.peck.get(), 1.0);
    assert_eq!(
        drill.edit("peck_mm", "4", &tools, 50.0),
        Err("Peck is 0 or 0.1 to 3.0 mm.".to_owned())
    );
    assert_eq!(
        drill
            .edit("peck_mm", "0", &tools, 50.0)
            .unwrap()
            .passes(&tools[1]),
        1
    );
    assert!(drill.options().get("direction").is_none());
    // Damage: Step-over 0 % and a peck beyond the depth read as the defaults.
    let mut o = pocket.options();
    o.insert("step_over_pct".into(), Value::from(0));
    let (p, bad) = OperationSettings::read(OpKind::Pocket, &o, &Map::new(), &tools, 50.0);
    assert_eq!((p.pocket.step_over.get(), bad), (40.0, 1));
    let mut o = drill.options();
    o.insert("peck_mm".into(), Value::from(5.0));
    let (d, bad) = OperationSettings::read(OpKind::Drill, &o, &Map::new(), &tools, 50.0);
    assert_eq!((d.peck.get(), d.tool.as_str(), bad), (1.0, "d", 1));
}

#[test]
fn c38_peck_depths_end_exactly_at_the_depth() {
    let tool = Tool::new_of(ToolKind::Drill, "d");
    let mut s = OperationSettings::new(OpKind::Drill, &tool, 50.0);
    s.depth = Depth::new(6.0).unwrap();
    s.peck = Peck::new(2.0).unwrap();
    assert_eq!(s.peck_depths(), [2.0, 4.0, 6.0]);
    assert_eq!(s.passes(&tool), 3);
    s.depth = Depth::new(5.0).unwrap();
    assert_eq!(s.peck_depths(), [2.0, 4.0, 5.0]);
    s.peck = Peck::new(0.0).unwrap();
    assert_eq!(s.peck_depths(), [5.0]);
}

/// Criteria 133 and 134: a V-carve's Max depth stops at its bit's cutting length unless
/// "Go deeper than the bit" is on; the default is the smaller of 3 mm and the length; a
/// stored value above the limit is kept as stored.
#[test]
fn c133_a_v_carve_stops_at_the_cutting_length_unless_it_may_go_deeper() {
    let mut v = Tool::new_of(ToolKind::VBit, "v");
    v.cutting_length = crate::units::CuttingLength::new(2.0);
    let tools = [v.clone()];
    let carve = OperationSettings::new(OpKind::VCarve, &v, 60.0);
    assert_eq!(carve.depth.get(), 2.0, "the smaller of 3 mm and the length");
    let long = Tool::new_of(ToolKind::VBit, "long");
    assert_eq!(
        OperationSettings::new(OpKind::VCarve, &long, 60.0)
            .depth
            .get(),
        3.0
    );
    assert_eq!(carve.depth_limit(&tools, 60.0), 2.0);
    assert_eq!(
        carve.edit("max_depth_mm", "2.5", &tools, 60.0),
        Err("Max depth is 0.1 to 2.0 mm.".to_owned())
    );
    assert_eq!(
        carve
            .edit("max_depth_mm", "1.5", &tools, 60.0)
            .unwrap()
            .depth
            .get(),
        1.5
    );
    let deeper = carve.edit("go_deeper", "on", &tools, 60.0).unwrap();
    assert!(deeper.go_deeper);
    assert_eq!(deeper.depth_limit(&tools, 60.0), 60.0);
    assert_eq!(
        deeper
            .edit("max_depth_mm", "20", &tools, 60.0)
            .unwrap()
            .depth
            .get(),
        20.0
    );
    assert_eq!(
        deeper.edit("max_depth_mm", "61", &tools, 60.0),
        Err("Max depth is 0.1 to 60.0 mm.".to_owned())
    );
    // Written always for a V-carve, read back; other kinds have none.
    assert_eq!(carve.options().get("go_deeper"), Some(&Value::Bool(false)));
    let stored = deeper.edit("max_depth_mm", "20", &tools, 60.0).unwrap();
    let (back, damaged) = OperationSettings::read(
        OpKind::VCarve,
        &stored.options(),
        &stored.settings(),
        &tools,
        60.0,
    );
    assert_eq!((back.depth.get(), back.go_deeper, damaged), (20.0, true, 0));
    // Switched off with a value above the limit, the value stays (the warn check names it).
    let off = stored.edit("go_deeper", "off", &tools, 60.0).unwrap();
    assert_eq!((off.depth.get(), off.go_deeper), (20.0, false));
    let pocket = OperationSettings::new(OpKind::Pocket, &Tool::default_with_id("f"), 60.0);
    assert!(pocket.options().get("go_deeper").is_none());
    assert_eq!(
        pocket.edit("go_deeper", "on", &[], 60.0),
        Err(String::new())
    );
}

/// `specs/hhhm-cnc-materials` criteria 12, 16: a typed spindle speed and an operation's own safe-range
/// position are stored in `op_settings`, read back, edited, and an empty text follows the source again.
#[test]
fn c12_c16_the_typed_spindle_speed_and_the_own_safe_range_round_trip_and_reset() {
    let tools = vec![Tool::default_with_id("a")];
    let s = OperationSettings::new(OpKind::Profile, &tools[0], 10.0);
    assert_eq!((s.rpm, s.safe_range), (None, None));
    let s = s.edit("rpm", "18,000", &tools, 10.0).unwrap();
    let s = s.edit("safe_range_pct", "27", &tools, 10.0).unwrap();
    assert_eq!(
        (s.rpm.unwrap().get(), s.safe_range.unwrap().get()),
        (18_000, 27)
    );
    let stored = s.settings();
    assert_eq!(
        (stored["rpm"].as_u64(), stored["safe_range_pct"].as_u64()),
        (Some(18_000), Some(27))
    );
    let (read, damaged) =
        OperationSettings::read(OpKind::Profile, &s.options(), &stored, &tools, 10.0);
    assert_eq!((read, damaged), (s.clone(), 0));
    for (field, text, message) in [
        ("rpm", "0", "Spindle speed is 1 to 100,000 rpm."),
        ("rpm", "100001", "Spindle speed is 1 to 100,000 rpm."),
        ("safe_range_pct", "101", "Safe range is 0 to 100 %."),
        ("safe_range_pct", "x", "Safe range is 0 to 100 %."),
    ] {
        assert_eq!(
            s.edit(field, text, &tools, 10.0),
            Err(message.to_owned()),
            "{field} {text}"
        );
    }
    let reset = s
        .edit("rpm", "", &tools, 10.0)
        .unwrap()
        .edit("safe_range_pct", "", &tools, 10.0)
        .unwrap();
    assert_eq!((reset.rpm, reset.safe_range), (None, None));
    assert!(
        reset.settings().get("rpm").is_none() && reset.settings().get("safe_range_pct").is_none()
    );
    // Damage reads as the default and is counted.
    let mut bad = stored.clone();
    bad.insert("safe_range_pct".into(), Value::from(101));
    bad.insert("rpm".into(), Value::from(0));
    let (read, damaged) =
        OperationSettings::read(OpKind::Profile, &s.options(), &bad, &tools, 10.0);
    assert_eq!((read.rpm, read.safe_range, damaged), (None, None, 2));
}

/// `specs/bkdk` S2b-C2: an operation's `output` is stored in `op_settings` only when set, read
/// back, kept by an edit of another field, and a damaged key reads as none and is counted.
#[test]
fn s2b_c2_the_operations_output_round_trips_and_damage_is_counted() {
    let tools = vec![Tool::default_with_id("a")];
    let mut s = OperationSettings::new(OpKind::Profile, &tools[0], 10.0);
    assert!(
        s.settings().get("output").is_none(),
        "written only when set"
    );
    s.output = Some(OperationOutput::new(2, Some(70)).unwrap());
    let stored = s.settings();
    assert_eq!(stored["output"], serde_json::json!({ "n": 2, "pct": 70 }));
    let (read, damaged) =
        OperationSettings::read(OpKind::Profile, &s.options(), &stored, &tools, 10.0);
    assert_eq!((read, damaged), (s.clone(), 0));
    let edited = s.edit("rpm", "12,000", &tools, 10.0).unwrap();
    assert_eq!(edited.output, s.output, "another edit keeps it");
    let mut bad = stored;
    bad.insert("output".into(), serde_json::json!({ "n": 0 }));
    let (read, damaged) =
        OperationSettings::read(OpKind::Profile, &s.options(), &bad, &tools, 10.0);
    assert_eq!((read.output, damaged), (None, 1));
}
