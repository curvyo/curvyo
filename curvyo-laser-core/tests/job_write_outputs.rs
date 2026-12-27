//! S2b-C3 (laser) and S2b-C7 (laser) of `specs/bkdk-canonical-machine-interface`, ADR 0hq1
//! decision 3: an operation's output words stand around its moves in the canonical text and in the
//! bytes the connector's translation writes. Goldens in `tests/fixtures/output/outputs/`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::missing_panics_doc)]

mod job_fixtures;

use curvyo_document_core::Point;
use curvyo_laser_core::job::{
    OutputPair, PlanCache, build_job, canonical_job, canonical_job_outputs, dialect,
};
use curvyo_laser_core::operations::OperationKind::Cut;
use curvyo_laser_core::{
    Addon, AirPump, AnalogOutput, Drive, FlowPercent, HookAddonId, OutputFormat,
};
use curvyo_library_core::OperationOutput;
use job_fixtures::{Page, leaf, line, own, plain};
use machine_formats_core::gcode::canonical::{self, Facts, Setup};
use machine_formats_core::gcode::{
    AirChoice, AirFlow, HookId, LaserSection, MachineConfig, OutputEntry, OutputKind, OutputNo,
    OutputTarget, PinNo,
};
use machine_formats_core::laser::{AirWord, Dialect};

const AIR: u16 = 1;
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
    let air = OutputTarget::Hook {
        id: HookId::new("air").unwrap(),
        safe: AirFlow::new(0).unwrap(),
    };
    let pin = |n| OutputTarget::Pin {
        number: PinNo::new(n).unwrap(),
    };
    vec![
        entry(AIR, OutputKind::Analog, air),
        entry(HOOK_DIGITAL, OutputKind::Digital, hook()),
        entry(HOOK_ANALOG, OutputKind::Analog, hook()),
        entry(PIN_DIGITAL, OutputKind::Digital, pin(3)),
        entry(PIN_ANALOG, OutputKind::Analog, pin(7)),
    ]
}

fn pair(n: u16, pct: Option<u8>) -> Option<OutputPair> {
    OperationOutput::new(n, pct)?.words(&outputs()).ok()
}

/// Three cuts one under the other, with a flow on the first when `air`.
fn page(air: bool) -> Page {
    let mut page = Page::new();
    if air {
        page.values().addons = vec![Addon::AirPump(AirPump {
            default_flow: FlowPercent::new(40).unwrap(),
            drive: Drive::Hook,
            output: AnalogOutput::new(0).unwrap(),
            hook: Some(HookAddonId::parse("air").unwrap()),
        })];
    }
    for (i, y) in [200.0, 150.0, 100.0].into_iter().enumerate() {
        page.operation(
            Cut,
            &format!("Cut {}", i + 1),
            own(Cut, 50.0, 600, 1),
            plain(),
            vec![leaf(vec![line(Point::new(20.0, y), Point::new(80.0, y))])],
        );
    }
    page
}

fn translate(
    format: OutputFormat,
    text: &str,
    air_output: Option<u16>,
    job: &curvyo_laser_core::job::Job,
) -> String {
    let parsed = canonical::parse(text).unwrap_or_else(|r| panic!("{r}"));
    let mut section = LaserSection::new(match format {
        OutputFormat::GrblHal => Dialect::GrblHal,
        _ => Dialect::Grbl,
    });
    section.header.clone_from(&job.machine.program.header);
    section.footer.clone_from(&job.machine.program.footer);
    if let Some(n) = air_output {
        section.air = AirChoice::Output {
            output: OutputNo::new(u32::from(n)).unwrap(),
            default_flow_pct: AirFlow::new(40).unwrap(),
        };
    }
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: outputs(),
    };
    let setup = Setup {
        config: Some(&config),
        ..Setup::default()
    };
    let facts = Facts {
        s_max: job.machine.max_power.get(),
        air: None,
    };
    canonical::write_dialect(&parsed, dialect(format).key(), &facts, &setup)
        .unwrap_or_else(|r| panic!("{}", r.text(canonical::Reader::Connector)))
        .text
}

fn golden(name: &str, actual: &str) {
    let path = format!(
        "{}/tests/fixtures/output/outputs/{name}.nc",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("CURVYO_WRITE_GOLDENS").is_some() {
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(actual, expected, "golden {name}");
}

/// The lines of `text` that are not a comment, with the moves reduced to `move` so the order
/// of words around moves reads at a glance.
fn shape(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.starts_with('(') && !l.starts_with(';'))
        .map(str::to_owned)
        .collect()
}

fn run(
    format: OutputFormat,
    air: bool,
    pairs: &[Option<OutputPair>],
    air_output: Option<u16>,
) -> (String, String) {
    let input = page(air).input;
    let built = build_job(&input, &[], &mut PlanCache::default());
    let job = &built.job;
    let word = if air {
        AirWord::Output {
            output: OutputNo::new(u32::from(AIR)).unwrap(),
            on_hook: true,
        }
    } else {
        AirWord::None
    };
    let canonical = canonical_job_outputs(job, word, pairs).text;
    let bytes = translate(format, &canonical, air_output, job);
    (canonical, bytes)
}

/// Index of the first line equal to `needle`.
fn at(lines: &[String], needle: &str) -> usize {
    lines
        .iter()
        .position(|l| l.starts_with(needle))
        .unwrap_or_else(|| panic!("no {needle} in {lines:#?}"))
}

#[test]
fn without_a_pair_the_text_is_what_it_was() {
    let input = page(false).input;
    let built = build_job(&input, &[], &mut PlanCache::default());
    let plain = canonical_job(&built.job, None).text;
    let none = canonical_job_outputs(&built.job, AirWord::None, &[None, None, None]).text;
    let short = canonical_job_outputs(&built.job, AirWord::None, &[]).text;
    assert_eq!(plain, none);
    assert_eq!(plain, short);
}

#[test]
fn s2b_c3_laser_a_digital_hook_stands_around_the_second_operation_only() {
    let (text, bytes) = run(
        OutputFormat::Grbl,
        false,
        &[None, pair(HOOK_DIGITAL, None), None],
        None,
    );
    golden("laser_hook_digital_canonical", &text);
    golden("laser_hook_digital", &bytes);
    let lines = shape(&text);
    let on = at(&lines, "M64 P3");
    let off = at(&lines, "M65 P3");
    // Cut 1's line ends at y 100, Cut 2's moves stand between, Cut 3 follows
    assert!(lines[..on].iter().any(|l| l.contains("Y100")), "{lines:#?}");
    assert!(lines[on..off].iter().any(|l| l.contains("Y150")));
    assert!(
        !lines[on..off]
            .iter()
            .any(|l| l.contains("Y100") || l.contains("Y200"))
    );
    assert!(lines[off..].iter().any(|l| l.contains("Y200")));
    assert!(bytes.contains("G4 P0"), "the hook's marker: {bytes}");
}

#[test]
fn s2b_c3_laser_an_analog_hook_takes_its_level_and_its_safe_value() {
    let (text, bytes) = run(
        OutputFormat::Grbl,
        false,
        &[None, pair(HOOK_ANALOG, Some(60)), None],
        None,
    );
    golden("laser_hook_analog_canonical", &text);
    golden("laser_hook_analog", &bytes);
    let lines = shape(&text);
    assert!(at(&lines, "M68 E4 Q60") < at(&lines, "M68 E4 Q0"));
}

#[test]
fn s2b_c3_laser_a_digital_pin_is_written_on_grblhal() {
    let (text, bytes) = run(
        OutputFormat::GrblHal,
        false,
        &[None, pair(PIN_DIGITAL, None), None],
        None,
    );
    golden("laser_pin_digital_canonical", &text);
    golden("laser_pin_digital", &bytes);
    let lines = shape(&bytes);
    assert!(at(&lines, "M62 P3") < at(&lines, "M63 P3"));
}

#[test]
fn s2b_c3_laser_an_analog_pin_is_written_on_grblhal() {
    let (text, bytes) = run(
        OutputFormat::GrblHal,
        false,
        &[None, pair(PIN_ANALOG, Some(70)), None],
        None,
    );
    golden("laser_pin_analog_canonical", &text);
    golden("laser_pin_analog", &bytes);
    let lines = shape(&bytes);
    assert!(at(&lines, "M67 E7 Q70") < at(&lines, "M67 E7 Q0"));
}

#[test]
fn s2b_c3_laser_a_pin_on_grbl_is_refused_by_the_dialect_with_the_words_of_s2b_c4() {
    let input = page(false).input;
    let built = build_job(&input, &[], &mut PlanCache::default());
    let text = canonical_job_outputs(
        &built.job,
        AirWord::None,
        &[None, pair(PIN_DIGITAL, None), None],
    )
    .text;
    let parsed = canonical::parse(&text).unwrap();
    let mut section = LaserSection::new(Dialect::Grbl);
    section.header = built.job.machine.program.header.clone();
    let config = MachineConfig {
        spindle: None,
        laser: Some(section),
        outputs: outputs(),
    };
    let setup = Setup {
        config: Some(&config),
        ..Setup::default()
    };
    let facts = Facts {
        s_max: 1000,
        air: None,
    };
    let refusal =
        canonical::write_dialect(&parsed, dialect(OutputFormat::Grbl).key(), &facts, &setup)
            .expect_err("GRBL 1.1 writes no M62");
    let said = refusal.text(canonical::Reader::Connector);
    assert!(
        said.contains("output 5 is a pin") && said.contains("M62"),
        "{said}"
    );
}

#[test]
fn s2b_c3_laser_two_operations_in_a_row_with_the_same_pair_carry_the_words_once() {
    let same = pair(HOOK_DIGITAL, None);
    let (text, bytes) = run(OutputFormat::Grbl, false, &[same.clone(), same, None], None);
    golden("laser_same_pair_merged_canonical", &text);
    golden("laser_same_pair_merged", &bytes);
    let lines = shape(&text);
    assert_eq!(lines.iter().filter(|l| l.starts_with("M64 P3")).count(), 1);
    assert_eq!(lines.iter().filter(|l| l.starts_with("M65 P3")).count(), 1);
    let (on, off) = (at(&lines, "M64 P3"), at(&lines, "M65 P3"));
    assert!(lines[on..off].iter().any(|l| l.contains("Y100")));
    assert!(lines[on..off].iter().any(|l| l.contains("Y150")));
    assert!(!lines[on..off].iter().any(|l| l.contains("Y200")));
}

#[test]
fn s2b_c3_laser_two_different_pairs_in_a_row_each_get_their_words() {
    let (text, _) = run(
        OutputFormat::Grbl,
        false,
        &[pair(HOOK_DIGITAL, None), pair(HOOK_ANALOG, Some(60)), None],
        None,
    );
    let lines = shape(&text);
    let order = [
        at(&lines, "M64 P3"),
        at(&lines, "M65 P3"),
        at(&lines, "M68 E4 Q60"),
        at(&lines, "M68 E4 Q0"),
    ];
    assert!(order.windows(2).all(|w| w[0] < w[1]), "{lines:#?}");
}

#[test]
fn s2b_c3_laser_the_flow_word_comes_first_then_the_on_word_then_the_moves_then_the_off_word() {
    let (text, bytes) = run(
        OutputFormat::Grbl,
        true,
        &[pair(HOOK_DIGITAL, None), pair(HOOK_ANALOG, Some(60)), None],
        Some(AIR),
    );
    golden("laser_flow_order_canonical", &text);
    golden("laser_flow_order", &bytes);
    let lines = shape(&text);
    let flow = at(&lines, "M68 E1 Q40");
    let on = at(&lines, "M64 P3");
    let first_move = lines.iter().position(|l| l.contains("Y100")).unwrap();
    let off = at(&lines, "M65 P3");
    assert!(
        flow < on && on < first_move && first_move < off,
        "{lines:#?}"
    );
    // the next flow word stands after this off word and before the next on word
    let next_flow = lines[off..]
        .iter()
        .position(|l| l.starts_with("M68 E1 Q40"))
        .map(|i| i + off)
        .expect("the next flow word");
    assert!(
        off < next_flow && next_flow < at(&lines, "M68 E4 Q60"),
        "{lines:#?}"
    );
}

#[test]
fn s2b_c7_laser_the_last_off_word_stands_before_the_final_spindle_off() {
    let (text, _) = run(
        OutputFormat::Grbl,
        false,
        &[None, None, pair(HOOK_DIGITAL, None)],
        None,
    );
    let lines = shape(&text);
    let off = at(&lines, "M65 P3");
    let m5 = lines.iter().rposition(|l| l.starts_with("M5")).unwrap();
    assert!(off < m5, "{lines:#?}");
    assert!(lines[off..m5].iter().all(|l| !l.contains("Y200")));
}

/// Round 3, architect 1: an operation without an output ends a run of equal pairs, so the words
/// stand twice, each time around its own operation only (Cut 1 Y200, Cut 3 Y100; Cut 2 Y150 bare).
#[test]
fn s2b_c3_laser_an_output_less_operation_between_two_equal_pairs_ends_the_run() {
    let same = pair(HOOK_DIGITAL, None);
    let (text, bytes) = run(OutputFormat::Grbl, false, &[same.clone(), None, same], None);
    golden("laser_bare_between_pairs_canonical", &text);
    golden("laser_bare_between_pairs", &bytes);
    {
        let out = &text;
        let lines = shape(out);
        let idx = |needle: &str, nth: usize| {
            lines
                .iter()
                .enumerate()
                .filter(|(_, l)| l.starts_with(needle))
                .nth(nth)
                .unwrap_or_else(|| panic!("no {needle} #{nth} in {lines:#?}"))
                .0
        };
        let (on1, off1, on2, off2) = (
            idx("M64 P3", 0),
            idx("M65 P3", 0),
            idx("M64 P3", 1),
            idx("M65 P3", 1),
        );
        assert!(on1 < off1 && off1 < on2 && on2 < off2, "{lines:#?}");
        assert_eq!(lines.iter().filter(|l| l.starts_with("M64 P3")).count(), 2);
        assert_eq!(lines.iter().filter(|l| l.starts_with("M65 P3")).count(), 2);
        let moves_between =
            |a: usize, b: usize| lines[a..b].iter().filter(|l| l.contains("Y150")).count();
        assert!(moves_between(off1, on2) > 0, "Cut 2 is bare: {lines:#?}");
        assert_eq!(moves_between(on1, off1), 0);
        assert_eq!(moves_between(on2, off2), 0);
    }
}
