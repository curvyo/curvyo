//! Tester for `specs/bkdk-canonical-machine-interface` S2b-C3 (mill) and S2b-C7: the words of an
//! operation's output stand where the mill may not stop: after the last approach rapid and
//! before the first feed, and after the last retract rapid. Compared as a whole against the
//! middle operation's moves taken alone; a hand-written file keeps the refusal.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use curvyo_cnc_core::{
    Depth, GcodeHeader, ItemOutline, JobData, JobOperation, OpKind, OperationSettings,
    OutputFormat, OutputPair, Peck, Side, Tool, ToolChange, ToolKind, build_job,
    canonical_job_mapped_outputs,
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
    let (built, _) =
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
    Run { text, bytes }
}

/// The motion lines of `text` between `on` and `off`, as `R` (G0) and `F` (G1, G2, G3), and the
/// words that are not motions kept as they are.
fn projection(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.starts_with('(') && !l.starts_with(';'))
        .filter_map(|l| {
            if l.starts_with("G0 ") {
                Some("R".to_owned())
            } else if l.starts_with("G1 ") || l.starts_with("G2 ") || l.starts_with("G3 ") {
                Some("F".to_owned())
            } else if l.starts_with('M') || l.starts_with('T') {
                Some(l.to_owned())
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn s2b_c7_the_on_word_sits_between_the_last_rapid_and_the_first_feed_and_the_off_word_after_the_last_retract()
 {
    for (on, off, pair) in [
        ("M64 P3", "M65 P3", pair(HOOK_DIGITAL, None)),
        ("M64 P3", "M65 P3", pair(HOOK_DIGITAL, None)),
    ] {
        let r = run(&three_profiles(), OutputFormat::Grbl, &[None, pair, None]);
        let p = projection(&r.text);
        let a = p.iter().position(|w| w == on).expect("on word");
        let b = p.iter().position(|w| w == off).expect("off word");
        assert_eq!(
            p.iter().filter(|w| *w == on).count(),
            1,
            "one on word: {p:?}"
        );
        assert_eq!(
            p.iter().filter(|w| *w == off).count(),
            1,
            "one off word: {p:?}"
        );
        assert_eq!(p[a - 1], "R", "the last rapid before the on word: {p:?}");
        assert_eq!(p[a + 1], "F", "the first feed after it: {p:?}");
        assert_eq!(p[b - 1], "R", "the last retract before the off word: {p:?}");
        assert_eq!(
            p[b + 1],
            "R",
            "a rapid after it (the next operation's approach): {p:?}"
        );
        assert!(
            p[a + 1..b].iter().all(|w| w == "R" || w == "F"),
            "no other word inside: {p:?}"
        );
        // taking the two words out gives the job without the field, whole
        let plain = run(&three_profiles(), OutputFormat::Grbl, &[None, None, None]);
        let without: Vec<&str> = r.text.lines().filter(|l| *l != on && *l != off).collect();
        assert_eq!(without, plain.text.lines().collect::<Vec<_>>());
    }
}

#[test]
fn s2b_c7_a_pin_on_grblhal_stands_in_the_same_places() {
    let r = run(
        &three_profiles(),
        OutputFormat::GrblHal,
        &[None, pair(PIN_DIGITAL, None), None],
    );
    let p = projection(&r.bytes);
    let a = p.iter().position(|w| w == "M62 P3").expect("on word");
    let b = p.iter().position(|w| w == "M63 P3").expect("off word");
    assert_eq!(p[a - 1], "R");
    assert_eq!(p[a + 1], "F");
    assert_eq!(p[b - 1], "R");
    assert_eq!(p[b + 1], "R");
}

#[test]
fn s2b_c3_two_operations_with_different_tools_get_the_pair_around_their_own_moves() {
    // operation 2 is a drill with another tool: its pair stands after the tool change, not before
    let r = run(
        &two_tools(),
        OutputFormat::Grbl,
        &[None, pair(HOOK_DIGITAL, None)],
    );
    let p = projection(&r.text);
    let on = p.iter().position(|w| w == "M64 P3").expect("on");
    let off = p.iter().position(|w| w == "M65 P3").expect("off");
    let change = p
        .iter()
        .position(|w| w.ends_with(" M6"))
        .expect("a tool change");
    assert!(change < on, "the tool change comes first: {p:?}");
    assert!(on < off);
    assert!(p[off + 1..].iter().all(|w| w != "M64 P3"), "{p:?}");
}

#[test]
fn s2b_c7_a_hand_written_hook_word_between_two_feeds_keeps_its_refusal() {
    let text = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nG0 X0 Y0 Z5\nG1 Z-1 F300\nG1 X10\nM64 P3\nG1 X20\nM65 P3\nG0 Z5\nM2\n";
    let parsed = match canonical::parse(text) {
        Ok(p) => p,
        Err(r) => panic!("{r}"),
    };
    let cfg = config(OutputFormat::Grbl);
    let setup = Setup {
        config: Some(&cfg),
        tools: &[],
        z_travel: None,
    };
    let refused = canonical::write_dialect(
        &parsed,
        OutputFormat::Grbl.dialect().key(),
        &Facts::default(),
        &setup,
    );
    assert!(
        refused.is_err(),
        "a hook word between two feeds must be refused"
    );
}
