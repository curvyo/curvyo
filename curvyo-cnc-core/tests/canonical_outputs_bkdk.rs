//! S2b-C3 (mill) and S2b-C7 of `specs/bkdk-canonical-machine-interface`, ADR 0hq1 decision 3: an
//! operation's output words stand around its moves in the canonical text and in the bytes the
//! connector's translation writes, and never between two cutting moves. Goldens in
//! `tests/fixtures/cnc_output_*.nc`; rewrite them with `CURVYO_WRITE_GOLDENS=1`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_cnc_core::{
    Depth, GcodeHeader, ItemOutline, JobData, JobOperation, OpKind, OperationSettings,
    OutputFormat, OutputPair, Peck, Side, Tool, ToolChange, ToolKind, build_job,
    canonical_job_mapped, canonical_job_mapped_outputs, canonical_pass_starts,
};
use curvyo_document_core::{Length, Point, Vec2};
use curvyo_library_core::OperationOutput;
use machine_formats_core::gcode::canonical::{self, Facts, Setup, ToolEntry, ToolNo};
use machine_formats_core::gcode::{
    AirFlow, HookId, MachineConfig, OutputEntry, OutputKind, OutputNo, OutputTarget, PinNo,
    SpindleSection,
};

const HOOK_DIGITAL: u16 = 3;
const HOOK_ANALOG: u16 = 4;
const PIN_DIGITAL: u16 = 5;
const PIN_ANALOG: u16 = 6;

fn entry(n: u16, kind: OutputKind, target: OutputTarget) -> OutputEntry {
    OutputEntry {
        output: OutputNo::new(u32::from(n)).unwrap(),
        name: None,
        kind,
        target,
    }
}

fn outputs() -> Vec<OutputEntry> {
    let hook = || OutputTarget::Hook {
        id: HookId::new("relay").unwrap(),
        safe: AirFlow::new(0).unwrap(),
    };
    let pin = |n| OutputTarget::Pin {
        number: PinNo::new(n).unwrap(),
    };
    vec![
        entry(HOOK_DIGITAL, OutputKind::Digital, hook()),
        entry(HOOK_ANALOG, OutputKind::Analog, hook()),
        entry(PIN_DIGITAL, OutputKind::Digital, pin(3)),
        entry(PIN_ANALOG, OutputKind::Analog, pin(7)),
    ]
}

fn pair(n: u16, pct: Option<u8>) -> Option<OutputPair> {
    OperationOutput::new(n, pct)?.words(&outputs()).ok()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> ItemOutline {
    ItemOutline {
        anchors: [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            .iter()
            .map(|&(x, y)| (Point::new(x, y), Vec2::ZERO, Vec2::ZERO))
            .collect(),
        closed: true,
    }
}

fn profile(tool: &Tool, at: f64) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Profile, tool, 10.0);
    settings.side = Side::Outside;
    settings.depth = Depth::new(4.0).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![vec![rect(at, 20.0, 40.0, 30.0)]],
        own_tabs: Vec::new(),
    }
}

fn drill(tool: &Tool) -> JobOperation {
    let mut settings = OperationSettings::new(OpKind::Drill, tool, 60.0);
    settings.depth = Depth::new(4.0).unwrap();
    settings.peck = Peck::new(2.0).unwrap();
    JobOperation {
        settings,
        tool: tool.clone(),
        items: vec![
            vec![rect(100.0, 30.0, 2.0, 2.0)],
            vec![rect(120.0, 30.0, 2.0, 2.0)],
        ],
        own_tabs: Vec::new(),
    }
}

fn three_profiles() -> Vec<JobOperation> {
    let mill = Tool::default_with_id("default");
    vec![
        profile(&mill, 20.0),
        profile(&mill, 80.0),
        profile(&mill, 140.0),
    ]
}

fn two_tools() -> Vec<JobOperation> {
    let mill = Tool::default_with_id("default");
    let bit = Tool::new_of(ToolKind::Drill, "5a1c2e3f-4b5d-4e6f-8a9b-0c1d2e3f4a5b");
    vec![profile(&mill, 20.0), drill(&bit)]
}

struct Run {
    text: String,
    bytes: String,
    starts: Vec<usize>,
    moves: usize,
}

fn config(format: OutputFormat) -> MachineConfig {
    MachineConfig {
        spindle: Some(SpindleSection::new(format.dialect())),
        laser: None,
        outputs: outputs(),
    }
}

/// The canonical text of `ops` with `pairs`, and the bytes the translation of `format` writes.
fn run(ops: &[JobOperation], format: OutputFormat, pairs: &[Option<OutputPair>]) -> Run {
    let safe = Length::from_mm(5.0);
    let job = build_job(ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "outputs",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let (built, starts) =
        canonical_job_mapped_outputs(&job, &header, ops[0].tool.rpm, &JobData::default(), pairs);
    let text = canonical::write(&built.program).text;
    let parsed = canonical::parse(&text).unwrap();
    let tools: Vec<ToolEntry> = built
        .tools
        .iter()
        .map(|(n, _)| ToolEntry {
            number: ToolNo(u16::try_from(*n).unwrap()),
            name: None,
            description: None,
        })
        .collect();
    let config = config(format);
    let setup = Setup {
        config: Some(&config),
        tools: &tools,
        z_travel: None,
    };
    // S2b-C7: a job Curvyo wrote is never refused where a mill may not stop
    let bytes =
        canonical::write_dialect(&parsed, format.dialect().key(), &Facts::default(), &setup)
            .unwrap_or_else(|r| panic!("refused: {}", r.text(canonical::Reader::Connector)))
            .text;
    Run {
        text,
        bytes,
        starts,
        moves: job.moves.len(),
    }
}

fn golden(name: &str, actual: &str) {
    let path = format!(
        "{}/tests/fixtures/cnc_output_{name}.nc",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_WRITE_GOLDENS").is_some() {
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(actual, expected, "golden {name}");
}

fn shape(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.starts_with('(') && !l.starts_with(';'))
        .map(str::to_owned)
        .collect()
}

fn at(lines: &[String], needle: &str) -> usize {
    lines
        .iter()
        .position(|l| l.starts_with(needle))
        .unwrap_or_else(|| panic!("no {needle} in {lines:#?}"))
}

fn is_cutting(line: &str) -> bool {
    line.starts_with("G1") || line.starts_with("G2") || line.starts_with("G3")
}

/// The moves between the on word and the off word of `text` are the second operation's: the
/// line before the on word moves rapidly and the line after the off word does too.
fn around(lines: &[String], on: &str, off: &str) {
    let (a, b) = (at(lines, on), at(lines, off));
    assert!(a < b, "{lines:#?}");
    let before = lines[..a].iter().rev().find(|l| l.starts_with('G'));
    assert!(before.is_none_or(|l| l.starts_with("G0")), "{before:?}");
    assert!(
        lines[a..b].iter().any(|l| is_cutting(l)),
        "cutting between the words"
    );
    let last_motion = lines[a..b]
        .iter()
        .rev()
        .find(|l| l.starts_with('G'))
        .unwrap();
    assert!(last_motion.starts_with("G0"), "the retract: {last_motion}");
}

#[test]
fn a_job_without_pairs_is_what_it_was() {
    let ops = three_profiles();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "outputs",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    let rpm = ops[0].tool.rpm;
    let plain = canonical_job_mapped(&job, &header, rpm, &JobData::default());
    for pairs in [&[][..], &[None, None, None][..]] {
        let with = canonical_job_mapped_outputs(&job, &header, rpm, &JobData::default(), pairs);
        assert_eq!(with, plain);
    }
}

#[test]
fn s2b_c3_mill_a_digital_hook_stands_around_the_second_operation_only() {
    let r = run(
        &three_profiles(),
        OutputFormat::Grbl,
        &[None, pair(HOOK_DIGITAL, None), None],
    );
    golden("hook_digital_canonical", &r.text);
    golden("hook_digital", &r.bytes);
    let lines = shape(&r.text);
    around(&lines, "M64 P3", "M65 P3");
    assert!(r.bytes.contains("G4 P0"), "the hook's marker: {}", r.bytes);
}

#[test]
fn s2b_c3_mill_an_analog_hook_takes_its_level_and_its_safe_value() {
    let r = run(
        &three_profiles(),
        OutputFormat::Grbl,
        &[None, pair(HOOK_ANALOG, Some(60)), None],
    );
    golden("hook_analog_canonical", &r.text);
    golden("hook_analog", &r.bytes);
    around(&shape(&r.text), "M68 E4 Q60", "M68 E4 Q0");
}

#[test]
fn s2b_c3_mill_a_digital_pin_is_written_on_grblhal() {
    let r = run(
        &three_profiles(),
        OutputFormat::GrblHal,
        &[None, pair(PIN_DIGITAL, None), None],
    );
    golden("pin_digital_canonical", &r.text);
    golden("pin_digital", &r.bytes);
    around(&shape(&r.bytes), "M62 P3", "M63 P3");
}

#[test]
fn s2b_c3_mill_an_analog_pin_is_written_on_grblhal() {
    let r = run(
        &three_profiles(),
        OutputFormat::GrblHal,
        &[None, pair(PIN_ANALOG, Some(70)), None],
    );
    golden("pin_analog_canonical", &r.text);
    golden("pin_analog", &r.bytes);
    around(&shape(&r.bytes), "M67 E7 Q70", "M67 E7 Q0");
}

#[test]
fn s2b_c3_mill_the_off_word_of_a_tool_stands_before_the_change_of_the_next() {
    let r = run(
        &two_tools(),
        OutputFormat::Grbl,
        &[pair(HOOK_DIGITAL, None), pair(HOOK_ANALOG, Some(60))],
    );
    golden("two_tools_canonical", &r.text);
    golden("two_tools", &r.bytes);
    let lines = shape(&r.text);
    let off = at(&lines, "M65 P3");
    let change = lines
        .iter()
        .position(|l| l.starts_with("T2"))
        .expect("the change");
    let next_on = at(&lines, "M68 E4 Q60");
    assert!(
        off < change && change < next_on,
        "off {off} change {change} on {next_on}: {lines:#?}"
    );
}

#[test]
fn s2b_c3_mill_the_same_pair_in_a_row_carries_the_words_once() {
    let same = pair(HOOK_DIGITAL, None);
    let r = run(
        &three_profiles(),
        OutputFormat::Grbl,
        &[same.clone(), same, None],
    );
    golden("same_pair_canonical", &r.text);
    golden("same_pair", &r.bytes);
    let lines = shape(&r.text);
    assert_eq!(lines.iter().filter(|l| l.starts_with("M64 P3")).count(), 1);
    assert_eq!(lines.iter().filter(|l| l.starts_with("M65 P3")).count(), 1);
}

#[test]
fn s2b_c7_mill_the_last_off_word_stands_before_the_final_spindle_off() {
    let r = run(
        &three_profiles(),
        OutputFormat::Grbl,
        &[None, None, pair(HOOK_DIGITAL, None)],
    );
    golden("last_off_canonical", &r.text);
    let lines = shape(&r.text);
    let off = at(&lines, "M65 P3");
    let m5 = lines.iter().rposition(|l| l.starts_with("M5")).unwrap();
    assert!(off < m5, "{lines:#?}");
    assert!(lines[off..m5].iter().all(|l| !l.starts_with("G1")));
}

#[test]
fn s2b_c7_mill_a_hand_written_hook_between_two_cutting_moves_is_still_refused() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nT1 M6\nM3 S1000\nG0 Z5\nG0 X10 Y10\nG1 Z-1 F300\nG1 X20 F300\nM64 P3\nG1 X30 F300\nG0 Z5\nM5\nG0 Z5\nM2\n";
    let parsed = canonical::parse(text).unwrap_or_else(|r| panic!("{r:?}"));
    let config = config(OutputFormat::Grbl);
    let setup = Setup {
        config: Some(&config),
        ..Setup::default()
    };
    let refused = canonical::write_dialect(
        &parsed,
        OutputFormat::Grbl.dialect().key(),
        &Facts::default(),
        &setup,
    );
    let said = refused
        .expect_err("a hook between two feeds must be refused")
        .text(canonical::Reader::Connector);
    assert!(said.contains("cannot stop here"), "{said}");
}

#[test]
fn s2b_c3_mill_every_move_keeps_a_start_on_its_own_instruction_and_the_pass_starts_follow() {
    let ops = three_profiles();
    let pairs = [None, pair(HOOK_DIGITAL, None), None];
    let r = run(&ops, OutputFormat::Grbl, &pairs);
    assert_eq!(r.starts.len(), r.moves);
    assert!(r.starts.windows(2).all(|w| w[0] <= w[1]), "{:?}", r.starts);
    // the second operation's first cutting move starts on its on word
    let parsed = canonical::parse(&r.text).unwrap();
    let written = canonical::write(&parsed.program);
    let blocks: Vec<usize> = r
        .starts
        .iter()
        .map(|&k| written.lines[k] as usize)
        .collect();
    let safe = Length::from_mm(5.0);
    let job = build_job(&ops, Length::from_mm(150.0), safe);
    let named = canonical_pass_starts(&job, &blocks);
    assert!(named.len() >= 3);
    let lines: Vec<&str> = r.text.lines().collect();
    let on_line = lines.iter().position(|l| l.starts_with("M64 P3")).unwrap() + 1;
    assert!(
        blocks.contains(&on_line),
        "a pass start names the on word's line {on_line}: {blocks:?}"
    );
}

/// Round 3, architect 1b: an operation without an output between two equal pairs ends the run,
/// so the on and off words stand twice and the middle operation has none around it.
#[test]
fn s2b_c3_mill_an_output_less_operation_between_two_equal_pairs_ends_the_run() {
    let same = pair(HOOK_DIGITAL, None);
    let r = run(
        &three_profiles(),
        OutputFormat::Grbl,
        &[same.clone(), None, same],
    );
    golden("bare_between_pairs_canonical", &r.text);
    golden("bare_between_pairs", &r.bytes);
    {
        let out = &r.text;
        let lines = shape(out);
        let nth = |needle: &str, n: usize| {
            lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.starts_with(needle))
                .nth(n)
                .unwrap_or_else(|| panic!("no {needle} #{n} in {lines:#?}"))
                .0
        };
        assert_eq!(lines.iter().filter(|l| l.starts_with("M64 P3")).count(), 2);
        assert_eq!(lines.iter().filter(|l| l.starts_with("M65 P3")).count(), 2);
        let (on1, off1, on2, off2) = (
            nth("M64 P3", 0),
            nth("M65 P3", 0),
            nth("M64 P3", 1),
            nth("M65 P3", 1),
        );
        assert!(on1 < off1 && off1 < on2 && on2 < off2, "{lines:#?}");
        // the middle operation cuts between the off word and the next on word
        assert!(
            lines[off1..on2].iter().any(|l| is_cutting(l)),
            "the bare operation cuts without the output: {lines:#?}"
        );
    }
}
