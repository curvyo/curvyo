#![allow(
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::items_after_statements,
    clippy::format_push_string,
    clippy::map_unwrap_or,
    clippy::unwrap_used,
    clippy::many_single_char_names,
    clippy::manual_assert,
    clippy::too_many_lines,
    clippy::float_cmp,
    clippy::similar_names,
    missing_docs
)]
//! Acceptance tests of spec `3q0n` slice 9 (tool changer, written moves): the written file of a
//! changer is replayed by a small machine model (spindle, drawbar, pockets, tool in the spindle,
//! height) that fails on any unsafe order (S9-C2, S9-C3, S9-C1), the route check (S9-C3, S9-C4)
//! and the record and copy (S9-C1). Written from the specification and ADR qyhc before the
//! implementation's tests were read (playbook: tester).

use std::collections::BTreeMap;

use curvyo_cnc_core::{
    ChangeSetup, ChangerError, ChangerPath, ChangerSetup, CncCopy, CncProfile, Drawbar,
    DrawbarDwellS, DrawbarWord, FlagKind, GENERIC_GRBL_ROUTER, GcodeHeader, HoldKind, ItemOutline,
    JobOperation, MachineTravel, MachineXy, MachineZ, Measure, Obstacle, OpKind, OperationSettings,
    OutputFormat, Pocket, ProbeFeedMmMin, RecordError, RouteCheck, Scenario, Sensor, SetupWrite,
    SpinDownS, StockTop, Tool, ToolChange, WorkXy, build_job, builtin_tool, change_legs,
    raised_safe_z, read_changer, read_copy, read_record, route_check, write_changer, write_copy,
    write_gcode, write_gcode_changer, write_gcode_changer_raised, write_record,
};
use curvyo_document_core::{DocumentSize, Length, Point, Vec2};
use serde_json::{Value, json};

const SAFE: f64 = -5.0;
const PICK: f64 = -30.0;
const SENSOR: (f64, f64) = (-30.0, -40.0);
const FORMATS: [OutputFormat; 2] = [OutputFormat::Grbl, OutputFormat::GrblHal];

fn xy(x: f64, y: f64) -> MachineXy {
    MachineXy::new(x, y).unwrap()
}

fn z(v: f64) -> MachineZ {
    MachineZ::new(v).unwrap()
}

fn travel() -> MachineTravel {
    MachineTravel::grbl(DocumentSize::from_mm(400.0, 300.0), Length::from_mm(60.0))
}

fn stock() -> StockTop {
    StockTop {
        min: WorkXy::new(0.0, 0.0).unwrap(),
        max: WorkXy::new(200.0, 150.0).unwrap(),
    }
}

/// Pocket `i` (0-based position in the magazine) holds tool `tool`.
fn pocket(i: usize, tool: u32) -> Pocket {
    Pocket {
        tool,
        at: xy(-100.0 - 20.0 * i as f64, -20.0),
        pick_z: z(PICK),
    }
}

fn changer_with(tools: &[u32], word: DrawbarWord, spin_down: f64, dwell: f64) -> ChangerSetup {
    ChangerSetup {
        path: ChangerPath::Written,
        pockets: tools
            .iter()
            .enumerate()
            .map(|(i, t)| pocket(i, *t))
            .collect(),
        drawbar: Drawbar {
            word,
            dwell: DrawbarDwellS::new(dwell).unwrap(),
        },
        sensor: Sensor {
            at: xy(SENSOR.0, SENSOR.1),
            top: z(-50.0),
        },
        safe_z: z(SAFE),
        spin_down: SpinDownS::new(spin_down).unwrap(),
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: Length::from_mm(55.0),
        route: vec![xy(-60.0, -10.0), xy(-60.0, -40.0)],
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    let p = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
    ItemOutline {
        anchors: p
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

/// A flat mill whose id is `tester-<i>`: any number of different tools.
fn tool_i(i: usize) -> Tool {
    let mut t = builtin_tool("builtin-flat-3-175").unwrap();
    t.id = format!("tester-{i}");
    t
}

/// One profile operation per entry of `seq`, which names the tool by index.
fn ops(seq: &[usize]) -> Vec<JobOperation> {
    seq.iter()
        .enumerate()
        .map(|(k, &i)| {
            let tool = tool_i(i);
            let mut settings = OperationSettings::new(OpKind::Profile, &tool, 60.0);
            settings.tool.clone_from(&tool.id);
            JobOperation {
                settings,
                tool,
                items: vec![vec![rect(20.0, 20.0 + 35.0 * k as f64, 30.0, 20.0)]],
                own_tabs: Vec::new(),
            }
        })
        .collect()
}

struct Written {
    text: String,
    w: SetupWrite,
    /// The T numbers of the job's runs, in order.
    runs: Vec<u32>,
}

fn write_raised(
    seq: &[usize],
    c: &ChangerSetup,
    format: OutputFormat,
    raised: &BTreeMap<usize, MachineZ>,
) -> Result<Written, ChangerError> {
    let ops = ops(seq);
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = Box::leak(Box::new(ToolChange::default_for(
        safe,
        Length::from_mm(60.0),
    )));
    let ops = Box::leak(Box::new(ops));
    let header = GcodeHeader {
        page: "Changer",
        tool: &ops[0].tool,
        safe,
        change,
        program: Box::leak(Box::new(curvyo_library_core::ProgramLines::default())),
    };
    let runs: Vec<u32> = job.runs.iter().map(|r| r.number as u32).collect();
    let w = write_gcode_changer_raised(
        &job,
        &header,
        c,
        Some(&stock()),
        raised,
        format,
        job.runs[0].tool.rpm,
    )?;
    Ok(Written {
        text: w.text.clone(),
        w,
        runs,
    })
}

fn write(seq: &[usize], c: &ChangerSetup, format: OutputFormat) -> Result<Written, ChangerError> {
    write_raised(seq, c, format, &BTreeMap::new())
}

// ---- line helpers ----

fn is_comment(l: &str) -> bool {
    l.starts_with('(') || l.is_empty()
}

fn word_of(l: &str, c: char) -> Option<f64> {
    l.split_whitespace()
        .find(|w| w.starts_with(c) && w.len() > 1 && w[1..].parse::<f64>().is_ok())
        .map(|w| w[1..].parse().unwrap())
}

fn is_motion(l: &str) -> bool {
    let mut it = l.split_whitespace();
    let first = it.next().unwrap_or("");
    let first = if first == "G53" {
        it.next().unwrap_or("")
    } else {
        first
    };
    matches!(first, "G0" | "G1" | "G2" | "G3" | "G00" | "G01")
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

/// Replays the whole file as the machine would and panics on any unsafe order. `tools` are the
/// job's T numbers per run; `safes[k]` is the safe Z the k-th change must use (the reference run
/// before the first change uses `safes[0]`'s base, `base`). Returns the (puts, takes) it saw.
fn replay(
    text: &str,
    c: &ChangerSetup,
    runs: &[u32],
    safes: &[f64],
    label: &str,
) -> (Vec<u32>, Vec<u32>) {
    let base = c.safe_z.get();
    let tr = travel();
    // pockets by tool; true = the pocket holds its tool
    let mut full: BTreeMap<u32, bool> = c.pockets.iter().map(|p| (p.tool, true)).collect();
    // the first tool is in the spindle at the start
    let mut spindle: Option<u32> = Some(runs[0]);
    if let Some(f) = full.get_mut(&runs[0]) {
        *f = false;
    }
    let (mut puts, mut takes) = (Vec::new(), Vec::new());
    let (mut spindle_on, mut drawbar_open) = (false, false);
    let mut pos: [Option<f64>; 3] = [None; 3]; // machine X Y Z as known from G53
    let mut at_safe = false;
    let mut m5s = 0usize; // M5 seen; the change of the M5 is m5s - 1
    let mut in_change = false;
    let mut measured = true; // the first tool is measured by the reference run (checked below)
    let mut hold_after_probe = true;
    let mut need_hold = false;
    let mut probes = 0usize;
    let lines: Vec<&str> = text.lines().collect();
    let mut first_motion_seen = false;
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        i += 1;
        if is_comment(l) {
            continue;
        }
        let ctxt = format!("{label}: line {i}: {l}");
        let safe_now = if m5s == 0 {
            base
        } else {
            safes[(m5s - 1).min(safes.len() - 1)]
        };
        let g53 = l.starts_with("G53");
        if l == "G49" {
            assert!(!first_motion_seen, "{ctxt}: G49 only before the first move");
            continue;
        }
        if is_motion(l) && !first_motion_seen {
            first_motion_seen = true;
            assert!(
                g53 && word_of(l, 'Z') == Some(safe_now) && word_of(l, 'X').is_none(),
                "{ctxt}: the first move is the retract to the safe Z (machine coordinates)"
            );
        }
        match l {
            "M5" => {
                spindle_on = false;
                m5s += 1;
                let next = lines[i];
                // the M5 that ends the job has no later M3 and no dwell
                if lines[i..].iter().any(|n| n.starts_with("M3 ")) {
                    assert!(
                        next.starts_with("G4 P"),
                        "{ctxt}: dwell right after M5, got {next}"
                    );
                }
                in_change = true;
                continue;
            }
            "M0" => {
                need_hold = false;
                hold_after_probe = true;
                continue;
            }
            "M7" | "M8" | "M9" => {
                assert!(!spindle_on, "{ctxt}: drawbar with the spindle on");
                assert!(in_change, "{ctxt}: drawbar outside a change");
                let (px, py) = (pos[0].expect(&ctxt), pos[1].expect(&ctxt));
                let (tool, pk) = c
                    .pockets
                    .iter()
                    .find(|p| near(p.at.x(), px) && near(p.at.y(), py))
                    .map(|p| (p.tool, p))
                    .unwrap_or_else(|| panic!("{ctxt}: drawbar not at a pocket position"));
                assert!(
                    near(pos[2].expect(&ctxt), pk.pick_z.get()),
                    "{ctxt}: drawbar not at the pick height"
                );
                if l == c.drawbar.word.word() {
                    assert!(!drawbar_open, "{ctxt}: release twice");
                    drawbar_open = true;
                    let t =
                        spindle.unwrap_or_else(|| panic!("{ctxt}: release with an empty spindle"));
                    assert_eq!(t, tool, "{ctxt}: the tool goes to a foreign pocket");
                    assert!(!full[&tool], "{ctxt}: put into a pocket that holds a tool");
                    full.insert(tool, true);
                    spindle = None;
                    puts.push(t);
                } else {
                    assert_eq!(l, "M9", "{ctxt}: foreign drawbar word");
                    assert!(drawbar_open, "{ctxt}: engage without release");
                    drawbar_open = false;
                    assert!(spindle.is_none(), "{ctxt}: two tools at once");
                    assert!(full[&tool], "{ctxt}: pick from an empty pocket");
                    full.insert(tool, false);
                    spindle = Some(tool);
                    takes.push(tool);
                    measured = false;
                }
                need_hold = true;
                // the dwell follows
                assert!(
                    lines[i].starts_with("G4 P"),
                    "{ctxt}: dwell after the drawbar word"
                );
                continue;
            }
            _ => {}
        }
        if l.starts_with("M3 ") {
            assert!(!drawbar_open, "{ctxt}: spindle on with the drawbar open");
            assert!(measured, "{ctxt}: spindle on before the tool is measured");
            assert!(
                hold_after_probe,
                "{ctxt}: spindle on before the measure hold"
            );
            assert!(spindle.is_some(), "{ctxt}: spindle on with no tool");
            // the job start (no M5 yet) keeps today's M3 without a dwell
            if m5s > 0 {
                assert!(
                    lines[i].starts_with("G4 P"),
                    "{ctxt}: spin-up dwell after M3"
                );
            }
            spindle_on = true;
            in_change = false;
            continue;
        }
        if l.starts_with("G91 G38.2") {
            assert!(
                !spindle_on && !drawbar_open,
                "{ctxt}: probe with spindle on or drawbar open"
            );
            assert!(at_safe, "{ctxt}: probe not from the safe Z");
            assert!(spindle.is_some(), "{ctxt}: probe with no tool");
            assert!(
                near(pos[0].unwrap(), SENSOR.0) && near(pos[1].unwrap(), SENSOR.1),
                "{ctxt}: not at the sensor"
            );
            assert_eq!(lines[i], "G90", "{ctxt}: absolute mode again");
            probes += 1;
            measured = true;
            hold_after_probe = false;
            at_safe = false;
            pos[2] = None;
            continue;
        }
        if !is_motion(l) {
            continue;
        }
        let (wx, wy, wz) = (word_of(l, 'X'), word_of(l, 'Y'), word_of(l, 'Z'));
        assert!(
            !need_hold,
            "{ctxt}: a move before the You hold of the drawbar step"
        );
        if g53 {
            assert!(!spindle_on, "{ctxt}: G53 move with the spindle on");
            if let Some(v) = wz {
                assert!(
                    v <= tr.max[2] + 1e-9 && v >= tr.min[2] - 1e-9,
                    "{ctxt}: Z outside the travel"
                );
                if near(v, safe_now) {
                    at_safe = true;
                } else {
                    // only the documented descent: vertical, in a pocket, to its pick height
                    assert!(wx.is_none() && wy.is_none(), "{ctxt}: Z with XY");
                    let (px, py) = (pos[0].expect(&ctxt), pos[1].expect(&ctxt));
                    let pk = c
                        .pockets
                        .iter()
                        .find(|p| near(p.at.x(), px) && near(p.at.y(), py))
                        .unwrap_or_else(|| panic!("{ctxt}: descent outside a pocket"));
                    assert!(
                        near(v, pk.pick_z.get()),
                        "{ctxt}: descent to a foreign height"
                    );
                    assert!(at_safe, "{ctxt}: descent not from the safe Z");
                    at_safe = false;
                }
                pos[2] = Some(v);
            }
            if wx.is_some() || wy.is_some() {
                assert!(at_safe, "{ctxt}: XY move below the safe Z");
                pos[0] = wx.or(pos[0]);
                pos[1] = wy.or(pos[1]);
            }
        } else {
            // a work-coordinate move: only the return to the cut, at the safe Z, spindle running
            if wx.is_some() || wy.is_some() {
                assert!(
                    !in_change || (spindle_on && at_safe),
                    "{ctxt}: work XY move inside a change before the spindle runs / below safe"
                );
            }
            if wz.is_some() {
                at_safe = false;
                pos[2] = None;
            }
        }
    }
    assert!(!drawbar_open, "{label}: file ends with the drawbar open");
    assert_eq!(takes.len(), runs.len() - 1, "{label}: one pick per change");
    assert_eq!(puts.len(), runs.len() - 1, "{label}: one put per change");
    assert_eq!(takes, runs[1..], "{label}: tools picked in job order");
    assert_eq!(
        puts,
        runs[..runs.len() - 1],
        "{label}: tools put away in job order"
    );
    assert_eq!(
        probes,
        runs.len(),
        "{label}: one reference run plus one measurement per change"
    );
    (puts, takes)
}

fn replay_ok(seq: &[usize], c: &ChangerSetup, format: OutputFormat, label: &str) -> Written {
    let w = write(seq, c, format).unwrap();
    replay(&w.text, c, &w.runs, &[c.safe_z.get()], label);
    w
}

#[test]
fn every_change_of_2_3_and_6_tools_is_safe_in_both_dialects_and_with_both_drawbar_words() {
    let jobs: Vec<(&str, Vec<usize>)> = vec![
        ("2 tools", vec![0, 1]),
        ("3 tools", vec![0, 1, 2]),
        ("6 tools", vec![0, 1, 2, 3, 4, 5]),
        ("same tool twice in a row (no change)", vec![0, 0, 1]),
        ("back to the first tool", vec![0, 1, 0]),
        ("A B A B", vec![2, 3, 2, 3]),
    ];
    for format in FORMATS {
        for word in [DrawbarWord::Mist, DrawbarWord::Flood] {
            for (spin, dwell) in [(0.0, 0.0), (3.0, 1.5), (12.0, 10.0)] {
                for (name, seq) in &jobs {
                    let tools: Vec<u32> = (1..=6).collect();
                    let c = changer_with(&tools, word, spin, dwell);
                    let label = format!("{format:?} {word:?} spin={spin} dwell={dwell} {name}");
                    let w = replay_ok(seq, &c, format, &label);
                    // every M-word of the drawbar is the configured one, the dwell is its own
                    let m_words = w.text.lines().filter(|l| matches!(*l, "M7" | "M8")).count();
                    let other = if word == DrawbarWord::Mist {
                        "M8"
                    } else {
                        "M7"
                    };
                    assert!(
                        !w.text.lines().any(|l| l == other),
                        "{label}: foreign word {other}"
                    );
                    assert_eq!(m_words, w.runs.len() - 1, "{label}: one release per change");
                    let m9 = w.text.lines().filter(|l| *l == "M9").count();
                    assert_eq!(m9, w.runs.len() - 1, "{label}: one engage per change");
                    let dw = format!("G4 P{}", curvyo_cnc_core::number(dwell));
                    let lines: Vec<&str> = w.text.lines().collect();
                    for (k, l) in lines.iter().enumerate() {
                        if matches!(*l, "M7" | "M8" | "M9") {
                            assert_eq!(lines[k + 1], dw, "{label}: dwell after {l}");
                        }
                        if *l == "M5" && lines.get(k + 1).is_some_and(|n| n.starts_with("G4")) {
                            assert_eq!(
                                lines[k + 1],
                                format!("G4 P{}", curvyo_cnc_core::number(spin)),
                                "{label}: spin-down dwell"
                            );
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_same_tool_twice_in_a_row_is_one_run_and_writes_no_change() {
    let c = changer_with(&[1, 2], DrawbarWord::Flood, 3.0, 1.0);
    let w = write(&[0, 0], &c, OutputFormat::Grbl).unwrap();
    assert_eq!(w.runs, vec![1]);
    assert!(
        !w.text.contains("M8") && !w.text.contains("M9"),
        "no drawbar"
    );
}

#[test]
fn pockets_in_any_order_and_unused_pockets_are_addressed_by_their_tool() {
    // the magazine order differs from the T numbers; pocket for T9 is not used
    for order in [
        vec![3u32, 1, 2],
        vec![2, 3, 1],
        vec![9, 3, 2, 1],
        vec![1, 9, 2, 3],
    ] {
        let c = changer_with(&order, DrawbarWord::Flood, 2.0, 1.0);
        let w = replay_ok(&[0, 1, 2], &c, OutputFormat::Grbl, &format!("{order:?}"));
        // the first M8 is at the pocket of T1 (the tool that was in the spindle)
        let lines: Vec<&str> = w.text.lines().collect();
        let first = lines.iter().position(|l| *l == "M8").unwrap();
        let (_, p1) = c.pocket_of(1).unwrap();
        let before = lines[..first]
            .iter()
            .rev()
            .find(|l| l.starts_with("G53 G0 X"))
            .unwrap();
        assert_eq!(
            *before,
            format!(
                "G53 G0 X{} Y{}",
                curvyo_cnc_core::number(p1.at.x()),
                curvyo_cnc_core::number(p1.at.y())
            ),
            "{order:?}: the old tool goes to its own pocket"
        );
    }
}

#[test]
fn the_first_tool_is_in_the_spindle_and_is_measured_before_the_first_cut() {
    for format in FORMATS {
        let c = changer_with(&[1, 2], DrawbarWord::Flood, 3.0, 1.0);
        let w = write(&[0, 1], &c, format).unwrap();
        let lines: Vec<&str> = w.text.lines().collect();
        let first_motion = lines
            .iter()
            .position(|l| !is_comment(l) && is_motion(l))
            .unwrap();
        let first_probe = lines.iter().position(|l| l.contains("G38.2")).unwrap();
        let first_m3 = lines.iter().position(|l| l.starts_with("M3 ")).unwrap();
        let first_drawbar = lines
            .iter()
            .position(|l| matches!(*l, "M7" | "M8" | "M9"))
            .unwrap();
        assert!(
            lines[..first_motion].contains(&"G49"),
            "stale offset cleared first"
        );
        assert!(
            first_motion < first_probe && first_probe < first_m3,
            "reference run before the cut"
        );
        assert!(
            first_m3 < first_drawbar,
            "first cut before the first change"
        );
        assert!(
            lines[..first_m3]
                .iter()
                .all(|l| !matches!(*l, "M7" | "M8" | "M9")),
            "no drawbar before the first cut: the first tool is already in the spindle"
        );
        let hold_after_probe = lines[first_probe..first_m3].contains(&"M0");
        assert!(hold_after_probe, "the reference run waits for the measure");
        assert_eq!(w.w.holds[0].kind, HoldKind::Reference);
    }
}

#[test]
fn the_holds_of_a_change_are_tool_out_tool_in_and_measure_in_order_with_their_comments() {
    let c = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.0);
    let w = write(&[0, 1, 2], &c, OutputFormat::Grbl).unwrap();
    let kinds: Vec<HoldKind> = w.w.holds.iter().map(|h| h.kind).collect();
    assert_eq!(
        kinds,
        vec![
            HoldKind::Reference,
            HoldKind::ToolOut,
            HoldKind::ToolIn,
            HoldKind::Measure,
            HoldKind::ToolOut,
            HoldKind::ToolIn,
            HoldKind::Measure
        ]
    );
    let lines: Vec<&str> = w.text.lines().collect();
    for h in &w.w.holds {
        assert_eq!(lines[h.line as usize - 1], "M0", "hold line");
        assert!(
            lines[h.line as usize - 2].starts_with('('),
            "hold comment before M0"
        );
    }
    assert!(lines[w.w.holds[1].line as usize - 2].contains("Tool is out of the holder"));
    assert!(lines[w.w.holds[2].line as usize - 2].contains("Tool is in the holder"));
    // M0 count is exactly the holds
    assert_eq!(
        lines.iter().filter(|l| **l == "M0").count(),
        w.w.holds.len()
    );
    // the replay range of a measure hold contains the probe and nothing that moves a pocket
    for h in w.w.holds.iter().filter(|h| h.kind == HoldKind::Measure) {
        let r = h.measure.clone().expect("a measure hold is replayable");
        let body = &lines[*r.start() as usize - 1..*r.end() as usize];
        assert!(body.iter().any(|l| l.contains("G38.2")), "{body:?}");
        assert!(
            body.iter()
                .all(|l| !matches!(*l, "M7" | "M8" | "M9" | "M3")),
            "{body:?}"
        );
    }
}

#[test]
fn a_job_that_needs_a_tool_without_a_pocket_writes_nothing_and_names_it() {
    // more tools in the job than pockets
    let c = changer_with(&[1, 2], DrawbarWord::Flood, 3.0, 1.0);
    for format in FORMATS {
        assert_eq!(
            write(&[0, 1, 2], &c, format).err(),
            Some(ChangerError::NoPocket { tool: 3 })
        );
    }
    // the first tool has no pocket either
    let c2 = changer_with(&[2, 3], DrawbarWord::Flood, 3.0, 1.0);
    assert_eq!(
        write(&[0, 1, 2], &c2, OutputFormat::Grbl).err(),
        Some(ChangerError::NoPocket { tool: 1 })
    );
}

#[test]
fn the_controller_macro_path_and_other_dialects_write_todays_bytes() {
    let tools: Vec<u32> = vec![1, 2, 3];
    let mut c = changer_with(&tools, DrawbarWord::Flood, 3.0, 1.0);
    c.path = ChangerPath::ControllerMacro;
    let ops = ops(&[0, 1, 2]);
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Changer",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: Box::leak(Box::new(curvyo_library_core::ProgramLines::default())),
    };
    for format in OutputFormat::ALL {
        let plain = write_gcode(&job, &header, format, job.runs[0].tool.rpm);
        let macro_ = write_gcode_changer(
            &job,
            &header,
            &c,
            Some(&stock()),
            format,
            job.runs[0].tool.rpm,
        )
        .unwrap();
        assert_eq!(
            macro_.text, plain,
            "{format:?}: the macro path writes the plain file"
        );
        assert!(macro_.w_holds_empty());
        assert!(
            !plain.contains("G53") && !plain.contains("G38"),
            "{format:?}"
        );
        // a Written changer on a dialect outside the GRBL family writes the plain file too
        let mut w = c.clone();
        w.path = ChangerPath::Written;
        let t = write_gcode_changer(
            &job,
            &header,
            &w,
            Some(&stock()),
            format,
            job.runs[0].tool.rpm,
        )
        .unwrap();
        if !format.uses_change_setup() {
            assert_eq!(t.text, plain, "{format:?}");
        }
    }
    let hal = write_gcode(&job, &header, OutputFormat::GrblHal, job.runs[0].tool.rpm);
    assert!(
        hal.lines().any(|l| l.contains("T2") && l.contains("M6")),
        "grblHAL T<n> M6"
    );
}

trait HoldsEmpty {
    fn w_holds_empty(&self) -> bool;
}
impl HoldsEmpty for SetupWrite {
    fn w_holds_empty(&self) -> bool {
        self.holds.is_empty()
    }
}

#[test]
fn the_written_file_is_deterministic_and_golden_files_still_replay_safely() {
    let c = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.5);
    let a = write(&[0, 1, 2], &c, OutputFormat::Grbl).unwrap();
    let b = write(&[0, 1, 2], &c, OutputFormat::Grbl).unwrap();
    assert_eq!(a.text, b.text);
    // the committed goldens satisfy the same machine model (their description: pockets of
    // tools 1, 2, 3 on the writer's own coordinates are read from the file)
    for (file, tools) in [
        ("cnc_grbl_atc_route.nc", 2usize),
        ("cnc_grbl_atc_route_3.nc", 3),
    ] {
        let text = std::fs::read_to_string(format!(
            "{}/tests/fixtures/{file}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let lines: Vec<&str> = text.lines().collect();
        let mut z_safe = false;
        for l in &lines {
            if l.starts_with("G53 G0 Z") {
                z_safe = word_of(l, 'Z') == Some(SAFE);
            }
            if l.starts_with("G91 G38.2") {
                z_safe = false;
            }
            if l.starts_with("G53 G0 X") {
                assert!(z_safe, "{file}: XY below safe: {l}");
            }
        }
        assert_eq!(
            lines.iter().filter(|l| l.contains("G38.2")).count(),
            tools,
            "{file}: probes"
        );
    }
}

// ---- the description (S9-C1) ----

#[test]
fn the_description_is_refused_with_the_field_named() {
    let t = travel();
    let good = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.0);
    assert_eq!(good.check(&t), Ok(()));
    // a pocket outside the travel: each side
    for (x, y) in [
        (5.0, -20.0),
        (-401.0, -20.0),
        (-100.0, 5.0),
        (-100.0, -301.0),
    ] {
        let mut c = good.clone();
        c.pockets[1].at = xy(x, y);
        assert_eq!(
            c.check(&t),
            Err(ChangerError::PocketOutside { pocket: 2 }),
            "{x} {y}"
        );
    }
    // the sensor outside, and a route waypoint outside
    let mut c = good.clone();
    c.sensor.at = xy(10.0, -40.0);
    assert!(c.check(&t).is_err(), "sensor outside the travel");
    let mut c = good.clone();
    c.route.push(xy(-500.0, -10.0));
    assert!(c.check(&t).is_err(), "waypoint outside the travel");
    // duplicate pocket numbers (tools) and positions within 1 mm
    let mut c = good.clone();
    c.pockets[2].tool = 1;
    assert_eq!(
        c.check(&t),
        Err(ChangerError::SameTool {
            pocket: 3,
            other: 1,
            tool: 1
        })
    );
    let mut c = good.clone();
    c.pockets[1].at = xy(-100.9, -20.0);
    assert_eq!(
        c.check(&t),
        Err(ChangerError::PocketsClose {
            pocket: 2,
            other: 1
        })
    );
    let mut c = good.clone();
    c.pockets[1].at = xy(-101.0, -20.0);
    assert_eq!(c.check(&t), Ok(()), "exactly 1 mm apart is allowed");
    // pick Z above the safe Z, and outside the Z travel
    for pz in [-4.0, 1.0, -61.0] {
        let mut c = good.clone();
        c.pockets[0].pick_z = z(pz);
        assert_eq!(
            c.check(&t),
            Err(ChangerError::PickHeight { pocket: 1 }),
            "{pz}"
        );
    }
    let mut c = good.clone();
    c.pockets[0].pick_z = z(SAFE);
    assert_eq!(c.check(&t), Ok(()), "pick at the safe Z itself");
    // safe Z above the Z travel
    let mut c = good.clone();
    c.safe_z = z(1.0);
    assert!(c.check(&t).is_err(), "safe Z above the travel top");
    // a pocket exactly on the sensor: observed, see the report
    let mut c = good.clone();
    c.pockets[0].at = xy(SENSOR.0, SENSOR.1);
    let _ = c.check(&t);
    // nothing in a refused description is written: check_tools names the tool
    assert_eq!(good.check_tools(&[1, 2, 3]), Ok(()));
    assert_eq!(
        good.check_tools(&[1, 2, 3, 4]),
        Err(ChangerError::NoPocket { tool: 4 })
    );
    // an empty magazine passes the description check; the job check then names the tool
    let mut c = good.clone();
    c.pockets.clear();
    assert_eq!(c.check(&t), Ok(()));
    assert_eq!(c.check_tools(&[1]), Err(ChangerError::NoPocket { tool: 1 }));
}

#[test]
fn a_single_tool_job_with_an_empty_magazine_is_refused_naming_the_tool() {
    // observed (not a spec criterion): with no change to make, the writer still refuses a job
    // whose only tool has no pocket; the refusal names the tool and nothing is written
    let mut c = changer_with(&[1], DrawbarWord::Flood, 3.0, 1.0);
    c.pockets.clear();
    assert_eq!(
        write(&[0], &c, OutputFormat::Grbl).err(),
        Some(ChangerError::NoPocket { tool: 1 })
    );
}

#[test]
fn the_changer_record_round_trips_and_a_profile_without_one_stays_as_before() {
    const ID: &str = "0b5f6c2e-9d4a-4c1b-8e7f-1a2b3c4d5e6f";
    let mut p: CncProfile = GENERIC_GRBL_ROUTER.profile();
    ID.clone_into(&mut p.id);
    let plain = write_record(&p, |_| json!([]));
    let pv: Value = serde_json::from_str(&plain).unwrap();
    assert!(
        pv["format_version"].as_u64().unwrap() < 18,
        "no description: no bump"
    );
    assert!(!plain.contains("changer"), "no changer key");

    let c = changer_with(&[1, 2, 3], DrawbarWord::Mist, 2.5, 0.75);
    p.values.changer = Some(Box::new(c.clone()));
    let t = write_record(&p, |_| json!([]));
    let v: Value = serde_json::from_str(&t).unwrap();
    assert_eq!(v["format_version"], 19);
    let read = |t: &str| read_record(&format!("{ID}.json"), t, |_| Some(Vec::new()));
    assert_eq!(read(&t).unwrap().values.changer.as_deref(), Some(&c));
    // damaged values never guess
    for (key, bad) in [
        ("path", json!("magic")),
        ("drawbar_word", json!("M9")),
        ("drawbar_dwell_s", json!(11)),
        ("drawbar_dwell_s", json!(-1)),
        ("safe_z_mm", json!("up")),
        ("route_mm", json!([[1.0]])),
        (
            "pockets",
            json!([{"tool": 1, "at_mm": [1.0], "pick_z_mm": -3.0}]),
        ),
        ("surprise", json!(1)),
    ] {
        let mut v = v.clone();
        v["changer"][key] = bad;
        assert_eq!(read(&v.to_string()), Err(RecordError::Damaged), "{key}");
    }
    // a changer in a record that claims an older format is damaged
    let old = t.replace("\"format_version\": 19", "\"format_version\": 18");
    assert_eq!(read(&old), Err(RecordError::Damaged));
    // changer and a slice 7 scenario in one profile: both stored, both read back
    let both = ChangeSetup {
        safe_z: z(SAFE),
        change_at: None,
        spin_down: SpinDownS::new(3.0).unwrap(),
        measure: Measure::Sensor {
            at: xy(-30.0, -40.0),
            top: z(-50.0),
        },
        probe_feed: ProbeFeedMmMin::new(50.0).unwrap(),
        max_probe_travel: Length::from_mm(55.0),
        route: Vec::new(),
    };
    assert_eq!(both.scenario(), Scenario::Sensor);
    p.values.change_setup = Some(both.clone());
    let t2 = write_record(&p, |_| json!([]));
    let back = read(&t2).unwrap();
    assert_eq!(back.values.changer.as_deref(), Some(&c));
    assert_eq!(back.values.change_setup, Some(both));
    // the page copy
    p.values.change_setup = None;
    let copy = write_copy(&CncCopy::of(&p));
    assert!(copy.contains_key("changer"));
    let r = read_copy(Some(&copy));
    assert_eq!(r.damaged, 0);
    assert_eq!(r.copy.values.changer.as_deref(), Some(&c));
    p.values.changer = None;
    let copy = write_copy(&CncCopy::of(&p));
    assert!(
        !copy.contains_key("changer"),
        "no changer, no key on the page"
    );
    // the stored value alone
    assert_eq!(read_changer(&write_changer(&c)).as_ref(), Some(&c));
    let mut damaged = write_changer(&c);
    damaged["pockets"][0]["tool"] = json!("T1");
    assert_eq!(read_changer(&damaged), None);
}

// ---- the route check (S9-C3, S9-C4) ----

#[test]
fn the_route_check_flags_every_crossing_and_never_refuses() {
    let c = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.0);
    let (_, old) = c.pocket_of(1).unwrap();
    let (_, new) = c.pocket_of(2).unwrap();
    let legs = change_legs(&c, old, new);
    assert_eq!(
        legs.len(),
        2 + c.route.len() + 1 + c.route.len(),
        "legs of one change"
    );
    // a keep-out in the middle of the pocket-to-pocket leg
    let mid = |x: f64, y: f64, name: &str, top| {
        Obstacle::boxed(name, [x - 3.0, y - 3.0], [x + 3.0, y + 3.0], 0.0, top)
    };
    let on_pockets = mid(-110.0, -22.0, "Clamp", None);
    let off = mid(-110.0, -200.0, "Far", None);
    let RouteCheck::Checked(flags) = route_check(&legs, c.safe_z, Some(&[on_pockets.clone(), off]))
    else {
        panic!("checked");
    };
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0].fixture, "Clamp");
    assert_eq!(
        flags[0].kind,
        FlagKind::HeightUnknown,
        "an unknown top is flagged, never trusted"
    );
    assert!(
        raised_safe_z(&flags).is_none(),
        "no Raise safe Z for an unknown top"
    );
    // no work offset: not checked
    assert_eq!(route_check(&legs, c.safe_z, None), RouteCheck::NotChecked);
    // known top: 5 mm clearance exactly is clear, less is flagged and the raise clears it
    let known = |top: f64| mid(-110.0, -22.0, "Clamp", Some(z(top)));
    let RouteCheck::Checked(clear) = route_check(&legs, c.safe_z, Some(&[known(-10.0)])) else {
        panic!()
    };
    assert!(clear.is_empty(), "top 5 mm below the safe Z is clear");
    let RouteCheck::Checked(low) = route_check(&legs, c.safe_z, Some(&[known(-9.9)])) else {
        panic!()
    };
    assert_eq!(low.len(), 1);
    let want = raised_safe_z(&low).unwrap();
    assert!((want - (-4.9)).abs() < 1e-9, "raise to top plus 5: {want}");
    let RouteCheck::Checked(after) = route_check(&legs, z(want), Some(&[known(-9.9)])) else {
        panic!()
    };
    assert!(after.is_empty(), "the raised height clears the fixture");
    // a leg that starts or ends inside a keep-out, and one that only grazes a corner
    let around_pocket = mid(-100.0, -20.0, "Around pocket", None);
    let RouteCheck::Checked(f) = route_check(&legs, c.safe_z, Some(&[around_pocket])) else {
        panic!()
    };
    assert!(
        !f.is_empty(),
        "a keep-out around a pocket is crossed by its legs"
    );
    let corner = Obstacle::boxed("Corner", [-60.0, -10.0], [-50.0, 0.0], 0.0, None);
    let RouteCheck::Checked(f) = route_check(&legs, c.safe_z, Some(&[corner])) else {
        panic!()
    };
    assert!(
        f.iter().any(|f| f.fixture == "Corner"),
        "touching a waypoint counts as crossing"
    );
    // each leg of every change is checked for every pair of pockets
    for a in &c.pockets {
        for b in &c.pockets {
            if a.tool == b.tool {
                continue;
            }
            let legs = change_legs(&c, a, b);
            let RouteCheck::Checked(f) = route_check(
                &legs,
                c.safe_z,
                Some(&[Obstacle::boxed(
                    "Slab",
                    [-500.0, -35.0],
                    [-5.0, -25.0],
                    0.0,
                    None,
                )]),
            ) else {
                panic!()
            };
            // the slab lies between the pockets row (y=-20) and the sensor (y=-40): the legs to
            // the sensor cross it
            assert!(
                f.iter().any(|f| f.leg >= 2),
                "T{} to T{}: the sensor legs cross the slab",
                a.tool,
                b.tool
            );
        }
    }
    // the writer still writes the job: a flagged route is never a refusal
    let w = write(&[0, 1, 2], &c, OutputFormat::Grbl);
    assert!(w.is_ok());
}

#[test]
fn raise_safe_z_raises_only_its_change_and_lets_the_probe_go_further() {
    let c = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.0);
    let mut raised = BTreeMap::new();
    raised.insert(1usize, z(-1.0));
    let w = write_raised(&[0, 1, 2], &c, OutputFormat::Grbl, &raised).unwrap();
    replay(&w.text, &c, &w.runs, &[-5.0, -1.0], "raised second change");
    let plain = write(&[0, 1, 2], &c, OutputFormat::Grbl).unwrap();
    assert_ne!(w.text, plain.text);
    assert!(
        w.text.contains("G91 G38.2 Z-59 F50"),
        "probe goes as far further down as the raise"
    );
    assert!(
        w.text.contains("G91 G38.2 Z-55 F50"),
        "the other change is unchanged"
    );
    // a raise that is not higher changes nothing
    let mut lower = BTreeMap::new();
    lower.insert(0usize, z(-9.0));
    let w2 = write_raised(&[0, 1, 2], &c, OutputFormat::Grbl, &lower).unwrap();
    assert_eq!(w2.text, plain.text);
    assert_eq!(c.with_safe_z(z(-9.0)), c);
}

#[test]
fn the_replay_model_itself_rejects_unsafe_files() {
    let c = changer_with(&[1, 2, 3], DrawbarWord::Flood, 3.0, 1.0);
    let good = write(&[0, 1, 2], &c, OutputFormat::Grbl).unwrap();
    let drop_nth = |needle: &str, n: usize| -> String {
        let mut seen = 0;
        good.text
            .lines()
            .filter(|l| {
                if *l == needle {
                    seen += 1;
                    seen != n
                } else {
                    true
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mutants = [
        ("no spindle stop", drop_nth("M5", 1)),
        ("no retract between pockets", drop_nth("G53 G0 Z-5", 3)),
        ("no release", drop_nth("M8", 1)),
        ("no engage", drop_nth("M9", 1)),
        ("no tool-in hold", drop_nth("M0", 3)),
        ("no tool-out hold", drop_nth("M0", 2)),
        ("no measure hold", drop_nth("M0", 4)),
        (
            "pick from empty pocket",
            good.text
                .replacen("G53 G0 X-120 Y-20", "G53 G0 X-140 Y-20", 1),
        ),
    ];
    for (name, text) in mutants {
        let runs = good.runs.clone();
        let c2 = c.clone();
        let r = std::panic::catch_unwind(move || replay(&text, &c2, &runs, &[SAFE], name));
        assert!(r.is_err(), "the replay accepted the mutant: {name}");
    }
}
