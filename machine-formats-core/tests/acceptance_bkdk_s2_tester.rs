//! Tester's acceptance tests of `specs/bkdk-canonical-machine-interface` slice 2 Outputs at the
//! level of the formats crate: S2-C1, S2-C2 (the config), S2-C3, S2-C4, S2-C5, S2-C7, S2-C8
//! (the translation). Written from specification.md before the implementation was read; the
//! expected texts are written here by hand, never blessed from the writer. Black-box: the JSON
//! form of `MachineConfig`, `canonical::parse` and `canonical::write_dialect`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, missing_docs)]

use machine_formats_core::gcode::MachineConfig;
use machine_formats_core::gcode::canonical::{Facts, Reader, Setup, parse, write_dialect};
use serde_json::{Value, json};

fn config(text: &str) -> MachineConfig {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("config must read: {e}\n{text}"))
}

fn pretty(c: &MachineConfig) -> String {
    let mut s = serde_json::to_string_pretty(c).unwrap();
    s.push('\n');
    s
}

/// Ok(text of the translation) or Err(connector words of the refusal).
fn translate(job: &str, key: &str, cfg: Option<&MachineConfig>) -> Result<String, String> {
    let setup = Setup {
        config: cfg,
        tools: &[],
        z_travel: None,
    };
    write_dialect(&parse(job).unwrap(), key, &Facts::default(), &setup)
        .map(|t| t.text)
        .map_err(|r| r.text(Reader::Connector))
}

/// Grbl-family laser machine with: 1 digital pin 3, 2 digital hook relay (safe 0), 3 analog hook
/// light, 4 analog pin 1.
const MAP: &str = r#"[
  {"output":1,"kind":"digital","target":{"pin":{"number":3}}},
  {"output":2,"kind":"digital","target":{"hook":{"id":"relay"}}},
  {"output":3,"kind":"analog","target":{"hook":{"id":"light"}}},
  {"output":4,"kind":"analog","target":{"pin":{"number":1}}}
]"#;

fn laser_cfg(dialect: &str) -> MachineConfig {
    config(&format!(
        r#"{{"format":2,"laser":{{"dialect":"{dialect}"}},"outputs":{MAP}}}"#
    ))
}

fn mill_cfg(dialect: &str) -> MachineConfig {
    config(&format!(
        r#"{{"format":2,"spindle":{{"dialect":"{dialect}"}},"outputs":{MAP}}}"#
    ))
}

// ---------------------------------------------------------------- S2-C1

#[test]
fn s2_c1_format_2_text_is_read_and_written_back_with_the_same_bytes() {
    let text = r#"{
  "format": 2,
  "laser": {
    "dialect": "laser-grblhal",
    "air": {
      "output": {
        "output": 7,
        "default_flow_pct": 60
      }
    }
  },
  "outputs": [
    {
      "output": 7,
      "name": "Air",
      "kind": "analog",
      "target": {
        "hook": {
          "id": "air-pump",
          "safe": 20
        }
      }
    },
    {
      "output": 999,
      "kind": "digital",
      "target": {
        "pin": {
          "number": 15
        }
      }
    }
  ]
}
"#;
    let c = config(text);
    assert_eq!(c.format(), 2);
    assert_eq!(pretty(&c), text);
}

#[test]
fn s2_c1_a_config_that_uses_no_output_is_written_at_format_1() {
    let c = config(r#"{"format":1,"laser":{"dialect":"laser-grbl"}}"#);
    let v: Value = serde_json::to_value(&c).unwrap();
    assert_eq!(v["format"], 1);
    assert!(v.get("outputs").is_none(), "{v}");
    assert_eq!(c.format(), 1);
    // outputs make it 2
    assert_eq!(laser_cfg("laser-grblhal").format(), 2);
}

#[test]
fn s2_c1_the_limits_of_the_fields_hold() {
    let one = |entry: &str| format!(r#"{{"format":2,"outputs":[{entry}]}}"#);
    // accepted edges: name 24 chars, output 1 and 999, pin 0 and 15, safe 100
    for ok in [
        r#"{"output":1,"name":"abcdefghijklmnopqrstuvwx","kind":"digital","target":{"pin":{"number":0}}}"#,
        r#"{"output":999,"kind":"analog","target":{"pin":{"number":15}}}"#,
        r#"{"output":5,"kind":"digital","target":{"hook":{"id":"a","safe":100}}}"#,
        r#"{"output":5,"kind":"digital","target":{"hook":{"id":"abcdefghijklmnopqrstuvwxyz-01234"}}}"#,
    ] {
        assert!(
            serde_json::from_str::<MachineConfig>(&one(ok)).is_ok(),
            "{ok}"
        );
    }
    // refused edges
    for bad in [
        r#"{"output":1,"name":"abcdefghijklmnopqrstuvwxy","kind":"digital","target":{"pin":{"number":0}}}"#,
        r#"{"output":1,"name":"café","kind":"digital","target":{"pin":{"number":0}}}"#,
        r#"{"output":0,"kind":"digital","target":{"pin":{"number":0}}}"#,
        r#"{"output":1000,"kind":"digital","target":{"pin":{"number":0}}}"#,
        r#"{"output":1,"kind":"digital","target":{"pin":{"number":16}}}"#,
        r#"{"output":1,"kind":"digital","target":{"hook":{"id":"abcdefghijklmnopqrstuvwxyz-012345"}}}"#,
        r#"{"output":1,"kind":"digital","target":{"hook":{"id":"UPPER"}}}"#,
        r#"{"output":1,"kind":"digital","target":{"hook":{"id":""}}}"#,
        r#"{"output":1,"kind":"digital","target":{"hook":{"id":"a","safe":101}}}"#,
        r#"{"output":1,"kind":"digital","target":{"pin":{"number":1,"safe":0}}}"#,
        r#"{"output":1,"kind":"relay","target":{"pin":{"number":1}}}"#,
    ] {
        assert!(
            serde_json::from_str::<MachineConfig>(&one(bad)).is_err(),
            "must be refused: {bad}"
        );
    }
}

#[test]
fn s2_c1_the_air_output_choice_is_one_variant_with_output_and_default_flow() {
    let c = config(
        r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"output":{"output":2,"default_flow_pct":35}}},
            "outputs":[{"output":2,"kind":"analog","target":{"hook":{"id":"air"}}}]}"#,
    );
    let v = serde_json::to_value(&c).unwrap();
    assert_eq!(
        v["laser"]["air"],
        json!({"output":{"output":2,"default_flow_pct":35}})
    );
}

// ---------------------------------------------------------------- S2-C2

fn refusal(text: &str) -> String {
    match serde_json::from_str::<MachineConfig>(text) {
        Ok(_) => panic!("must be refused: {text}"),
        Err(e) => e.to_string(),
    }
}

fn pin(n: u32, p: u32) -> String {
    format!(r#"{{"output":{n},"kind":"digital","target":{{"pin":{{"number":{p}}}}}}}"#)
}

fn hook(n: u32, id: &str) -> String {
    format!(r#"{{"output":{n},"kind":"digital","target":{{"hook":{{"id":"{id}"}}}}}}"#)
}

#[test]
fn s2_c2_the_two_rules_with_their_text_in_the_spec_are_refused_in_those_words() {
    let a = refusal(&format!(
        r#"{{"format":2,"outputs":[{},{}]}}"#,
        pin(3, 1),
        pin(3, 2)
    ));
    assert!(a.contains("outputs[1].output: 3 is also outputs[0]"), "{a}");
    let b = refusal(&format!(
        r#"{{"format":2,"outputs":[{},{},{}]}}"#,
        hook(1, "air"),
        pin(2, 1),
        hook(3, "air")
    ));
    assert!(
        b.contains("outputs[2].target.hook: air is already driven by outputs[0]"),
        "{b}"
    );
}

#[test]
fn s2_c2_every_other_rule_names_the_path_of_the_broken_field() {
    let cases: Vec<(String, &str)> = vec![
        (
            format!(r#"{{"format":2,"outputs":[{}]}}"#, pin(1, 16)),
            "outputs[0].target.pin.number",
        ),
        (
            format!(r#"{{"format":2,"outputs":[{}]}}"#, hook(1, "Bad Id")),
            "outputs[0].target.hook.id",
        ),
        (
            r#"{"format":2,"outputs":[{"output":1,"kind":"digital","target":{"hook":{"id":"a","safe":101}}}]}"#
                .into(),
            "outputs[0].target.hook.safe",
        ),
        (
            r#"{"format":2,"outputs":[{"output":1,"kind":"digital","target":{"pin":{"number":1,"safe":5}}}]}"#
                .into(),
            "outputs[0].target.pin.safe",
        ),
        (
            // a digital entry as the air output
            r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"output":{"output":1,"default_flow_pct":50}}},
                "outputs":[{"output":1,"kind":"digital","target":{"hook":{"id":"air"}}}]}"#
                .into(),
            "laser.air.output",
        ),
        (
            // an air output that no entry holds
            r#"{"format":2,"laser":{"dialect":"laser-grblhal","air":{"output":{"output":9,"default_flow_pct":50}}}}"#
                .into(),
            "laser.air.output",
        ),
        (
            format!(
                r#"{{"format":2,"outputs":[{}]}}"#,
                (1..=17)
                    .map(|n| pin(n, 0))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            "outputs[16]",
        ),
    ];
    for (text, path) in cases {
        let e = refusal(&text);
        assert!(e.contains(path), "expected path {path} in: {e}");
    }
}

#[test]
fn s2_c2_an_unannounced_hook_id_is_not_a_config_error_and_exactly_16_are_read() {
    let sixteen: Vec<String> = (1..=16).map(|n| pin(n, n - 1)).collect();
    let c = config(&format!(
        r#"{{"format":2,"outputs":[{}]}}"#,
        sixteen.join(",")
    ));
    assert_eq!(c.outputs.len(), 16);
    config(&format!(
        r#"{{"format":2,"outputs":[{}]}}"#,
        hook(1, "not-installed-yet")
    ));
}

// ---------------------------------------------------------------- S2-C3

const LASER_HEAD: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n";

#[test]
fn s2_c3_all_six_words_on_a_hook_write_the_dwell_and_the_marker_with_their_value() {
    // 2 is a digital hook, 3 an analog hook; spec: on a hook all six words mean the same.
    let job = format!(
        "{LASER_HEAD}G1 X1 Y0 S500 F6000\nG0 X2 Y0\nM62 P2\nG0 X3 Y0\nM63 P2\nG0 X4 Y0\nM64 P2\nG0 X5 Y0\n\
         M65 P2\nG0 X6 Y0\nM67 E3 Q40\nG0 X7 Y0\nM68 E3 Q0\nG0 X8 Y0\nG1 X9 Y0 S500\nM5\nM2\n"
    );
    let got = translate(&job, "laser-grbl", Some(&laser_cfg("laser-grbl"))).unwrap();
    let want = "G21\nG90\nG17\nM5\nM4 S0\nG1 X1.000 Y0.000 F6000 S500\nG0 X2.000 Y0.000\n\
        G4 P0\n(curvyo addon relay 100)\nG0 X3.000 Y0.000\n\
        G4 P0\n(curvyo addon relay 0)\nG0 X4.000 Y0.000\n\
        G4 P0\n(curvyo addon relay 100)\nG0 X5.000 Y0.000\n\
        G4 P0\n(curvyo addon relay 0)\nG0 X6.000 Y0.000\n\
        G4 P0\n(curvyo addon light 40)\nG0 X7.000 Y0.000\n\
        G4 P0\n(curvyo addon light 0)\nG0 X8.000 Y0.000\nG1 X9.000 Y0.000\nM5\n";
    assert_eq!(got, want);
}

/// Defect probe: a switch between the last burn and a dark return move must not vanish.
#[test]
fn s2_c3_a_switch_after_the_last_burn_and_before_a_dark_return_move_is_kept() {
    let job =
        format!("{LASER_HEAD}G0 X0 Y0\nM64 P2\nG1 X5 Y0 S500 F6000\nM65 P2\nG0 X0 Y0\nM5\nM2\n");
    let got = translate(&job, "laser-grbl", Some(&laser_cfg("laser-grbl"))).unwrap();
    assert_eq!(got.matches("(curvyo addon relay 100)").count(), 1, "{got}");
    assert_eq!(
        got.matches("(curvyo addon relay 0)").count(),
        1,
        "the M65 after the burn was dropped without a word:\n{got}"
    );
}

/// Defect probe: a level on a hook in a job whose moves are all rapids must not vanish.
#[test]
fn s2_c3_a_level_between_two_rapids_at_the_end_of_a_job_is_kept() {
    let job = format!("{LASER_HEAD}G0 X0 Y0\nM67 E3 Q40\nG0 X5 Y0\nM68 E3 Q0\nM5\nM2\n");
    let got = translate(&job, "laser-grbl", Some(&laser_cfg("laser-grbl"))).unwrap();
    assert!(
        got.contains("(curvyo addon light 40)"),
        "M67 dropped:\n{got}"
    );
    assert!(got.contains("(curvyo addon light 0)"), "{got}");
}

#[test]
fn s2_c3_a_level_on_a_hook_is_the_percent_and_q_outside_0_to_100_is_refused_with_its_line() {
    let job = format!("{LASER_HEAD}G0 X0 Y0\nM68 E3 Q130\nM5\nM2\n");
    let e = translate(&job, "laser-grbl", Some(&laser_cfg("laser-grbl"))).unwrap_err();
    assert_eq!(e, "Line 6: Q 130 is outside 0 to 100");
}

#[test]
fn s2_c3_the_hook_output_in_a_spindle_job_is_written_between_the_rapids() {
    // previously a spindle job refused the marker (qg91 48/49); now it runs
    let job = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\n\
               M62 P2\nG0 X20 Y10\nM63 P2\nG0 Z5\nM5\nM2\n";
    let got = translate(job, "mill-grbl", Some(&mill_cfg("mill-grbl"))).unwrap();
    assert!(
        got.contains(
            "G0 X10 Y10\nG4 P0\n(curvyo addon relay 100)\nG0 X20\nG4 P0\n(curvyo addon relay 0)\n"
        ),
        "{got}"
    );
    assert!(
        !got.contains("M62") && !got.contains("M63"),
        "no pin word for a hook:\n{got}"
    );
}

// ---------------------------------------------------------------- S2-C4

#[test]
fn s2_c4_a_pin_on_grblhal_writes_the_word_with_the_pins_number_at_the_place_of_the_job() {
    let job = format!(
        "{LASER_HEAD}M64 P1\nG0 X0 Y0\nG1 X1 Y0 S500 F6000\nM65 P1\nG0 X2 Y0\nM67 E4 Q50\nG0 X3 Y0\n\
         M68 E4 Q0\nG1 X4 Y0 S500\nM5\nM2\n"
    );
    let got = translate(&job, "laser-grblhal", Some(&laser_cfg("laser-grblhal"))).unwrap();
    let want = "G21\nG90\nG17\nM5\nM4 S0\nM64 P3\nG0 X0.000 Y0.000\nG1 X1.000 Y0.000 F6000 S500\n\
                M65 P3\nG0 X2.000 Y0.000\nM67 E1 Q50\nG0 X3.000 Y0.000\nM68 E1 Q0\nG1 X4.000 Y0.000\nM5\n";
    assert_eq!(got, want);
}

#[test]
#[allow(clippy::single_element_loop)] // the loop keeps the shape of the mill's list below
fn s2_c4_a_controller_without_the_word_refuses_with_the_line_and_never_drops_it() {
    let job = format!("{LASER_HEAD}G0 X0 Y0\nM64 P1\nG0 X1 Y0\nM5\nM2\n");
    for key in ["laser-grbl"] {
        let e = translate(&job, key, Some(&laser_cfg(key))).unwrap_err();
        // The spec words are "Line n: output 2 is a pin and this controller has no M64"; the
        // architect's ADR (decision 6) names the dialect. Either way: line, output, pin, word.
        assert!(e.starts_with("Line 6: output 1 is a pin and "), "{e}");
        assert!(e.contains("M64"), "{e}");
    }
    let mill =
        "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S9000\nG0 Z5\nM64 P1\nG0 X1\nM5\nM2\n";
    for key in ["mill-grbl", "mill-smoothie", "mill-linuxcnc"] {
        let e = translate(mill, key, Some(&mill_cfg(key))).unwrap_err();
        assert!(
            e.starts_with("Line 5: output 1 is a pin and "),
            "{key}: {e}"
        );
    }
}

// ---------------------------------------------------------------- S2-C5

#[test]
fn s2_c5_an_output_the_config_does_not_hold_is_refused_as_today() {
    let job = format!("{LASER_HEAD}G0 X0 Y0\nM64 P9\nM5\nM2\n");
    let words = "Line 6: output 9 is not mapped on this machine";
    assert_eq!(
        translate(&job, "laser-grblhal", Some(&laser_cfg("laser-grblhal"))).unwrap_err(),
        words
    );
    // no config at all
    assert_eq!(translate(&job, "laser-grblhal", None).unwrap_err(), words);
    // a config with no outputs
    let none = config(r#"{"format":1,"laser":{"dialect":"laser-grblhal"}}"#);
    assert_eq!(
        translate(&job, "laser-grblhal", Some(&none)).unwrap_err(),
        words
    );
    // an analog word with no output
    let job2 = format!("{LASER_HEAD}G0 X0 Y0\nM67 E8 Q10\nM5\nM2\n");
    assert_eq!(
        translate(&job2, "laser-grblhal", Some(&none)).unwrap_err(),
        "Line 6: output 8 is not mapped on this machine"
    );
}

// ---------------------------------------------------------------- S2-C7

#[test]
fn s2_c7_a_hook_change_in_the_middle_of_a_cut_is_refused_with_its_block() {
    let job = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG1 Z-1 F300\nG1 X10\n\
               M65 P2\nG1 X20\nG0 Z5\nM5\nM2\n";
    let e = translate(job, "mill-grblhal", Some(&mill_cfg("mill-grblhal"))).unwrap_err();
    assert_eq!(
        e,
        "Line 7: output 2 is on a hook and the machine cannot stop here"
    );
}

#[test]
fn s2_c7_between_rapids_at_the_start_and_at_the_end_a_hook_change_is_allowed() {
    let cfg = mill_cfg("mill-grblhal");
    // at the job's start (before any motion), between rapids
    let ok = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nM62 P2\nG0 Z5\nG0 X1\nM63 P2\nG0 X2\nG0 Z5\nM5\nM63 P2\nM2\n";
    assert!(translate(ok, "mill-grblhal", Some(&cfg)).is_ok());
}

#[test]
fn s2_c7_a_pin_output_is_never_refused_by_the_rule() {
    let job = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG1 Z-1 F300\nG1 X10\n\
               M65 P1\nG1 X20\nG0 Z5\nM5\nM2\n";
    let got = translate(job, "mill-grblhal", Some(&mill_cfg("mill-grblhal"))).unwrap();
    assert!(got.contains("G1 X10\nM65 P3\nG1 X20\n"), "{got}");
}

// ---------------------------------------------------------------- S2-C8

fn air_cfg(air: &str, entry: &str) -> MachineConfig {
    config(&format!(
        r#"{{"format":2,"laser":{{"dialect":"laser-grblhal","air":{air}}},"outputs":[{entry}]}}"#
    ))
}

const AIR_OUT_JOB: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nM68 E5 Q40\nG0 X0 Y0\n\
    G1 X5 Y0 S500 F6000\nM68 E5 Q80\nG0 X0 Y5\nG1 X5 Y5 S500 F6000\nM68 E5 Q0\nM5\nM2\n";
const AIR_MARKER_JOB: &str = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\n(curvyo addon air 40)\nG0 X0 Y0\n\
    G1 X5 Y0 S500 F6000\n(curvyo addon air 80)\nG0 X0 Y5\nG1 X5 Y5 S500 F6000\n(curvyo addon air 0)\nM5\nM2\n";

#[test]
fn s2_c8_a_hook_air_output_writes_the_bytes_of_the_format_1_marker_choice() {
    let through = air_cfg(
        r#"{"output":{"output":5,"default_flow_pct":50}}"#,
        r#"{"output":5,"kind":"analog","target":{"hook":{"id":"air"}}}"#,
    );
    let oracle = config(
        r#"{"format":1,"laser":{"dialect":"laser-grblhal","air":{"marker":{"hook":"air","default_flow_pct":50}}}}"#,
    );
    let a = translate(AIR_OUT_JOB, "laser-grblhal", Some(&through)).unwrap();
    let b = translate(AIR_MARKER_JOB, "laser-grblhal", Some(&oracle)).unwrap();
    assert_eq!(a, b);
    // and the spelled-out expectation: dwell and marker, no M68 word
    assert!(
        a.contains("G4 P0\n(curvyo addon air 40)\nG0 X0.000 Y0.000\n"),
        "{a}"
    );
    assert!(a.contains("G4 P0\n(curvyo addon air 80)\n"), "{a}");
    assert!(!a.contains("M68") && !a.contains("M67"), "{a}");
}

#[test]
fn s2_c8_a_pin_air_output_writes_the_bytes_of_the_format_1_analog_choice() {
    let through = air_cfg(
        r#"{"output":{"output":5,"default_flow_pct":50}}"#,
        r#"{"output":5,"kind":"analog","target":{"pin":{"number":1}}}"#,
    );
    let oracle = config(
        r#"{"format":1,"laser":{"dialect":"laser-grblhal","air":{"analog":{"output":1,"default_flow_pct":50}}}}"#,
    );
    // the oracle job of format 1 carries the pump with the machine's own word
    let a = translate(AIR_OUT_JOB, "laser-grblhal", Some(&through)).unwrap();
    let b = translate(AIR_MARKER_JOB, "laser-grblhal", Some(&oracle)).unwrap();
    assert_eq!(a, b);
    assert!(a.contains("M67 E1 Q40\n"), "{a}");
}

#[test]
fn s2_c8_a_hand_written_marker_is_read_in_any_config_and_both_run_in_file_order() {
    // marker names an add-on that an output also drives: both stay, in file order
    let cfg = air_cfg(
        r#"{"output":{"output":5,"default_flow_pct":50}}"#,
        r#"{"output":5,"kind":"analog","target":{"hook":{"id":"air"}}}"#,
    );
    let job = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG1 X1 Y0 S500 F6000\n(curvyo addon air 10)\nG0 X2 Y0\nM68 E5 Q20\nG0 X3 Y0\nG1 X4 Y0 S500\nM5\nM2\n";
    let got = translate(job, "laser-grblhal", Some(&cfg)).unwrap();
    let i = got.find("(curvyo addon air 10)").expect("first marker");
    let j = got.find("(curvyo addon air 20)").expect("second marker");
    assert!(i < j, "{got}");
    // a marker for an add-on in a config of format 1
    let old = config(r#"{"format":1,"laser":{"dialect":"laser-grblhal"}}"#);
    let job2 = "(curvyo canonical 1 laser)\nG21\nG90\nM4 S0\nG1 X0 Y0 S500 F600\n(curvyo addon light 100)\nG0 X1 Y0\nG1 X2 Y0 S500\nM5\nM2\n";
    let got2 = translate(job2, "laser-grblhal", Some(&old)).unwrap();
    assert!(
        got2.contains(
            "G1 X0.000 Y0.000 F600 S500\nG4 P0\n(curvyo addon light 100)\nG0 X1.000 Y0.000\n"
        ),
        "{got2}"
    );
}

/// Defect probe (found by the real run): two output changes in a row keep the order of the file.
#[test]
fn s2_c3_two_changes_in_a_row_are_written_in_file_order() {
    let job = format!(
        "{LASER_HEAD}G1 X1 Y0 S500 F6000\nM65 P2\nM67 E3 Q20\nG0 X2 Y0\nG1 X3 Y0 S500\nM5\nM2\n"
    );
    let got = translate(&job, "laser-grbl", Some(&laser_cfg("laser-grbl"))).unwrap();
    let relay = got.find("(curvyo addon relay 0)").expect("relay marker");
    let light = got.find("(curvyo addon light 20)").expect("light marker");
    assert!(relay < light, "the file has M65 P2 before M67 E3:\n{got}");
}

/// Defect probe: the air output changes in a row with a relay also keep file order.
#[test]
fn s2_c8_the_air_change_and_a_relay_change_in_a_row_keep_file_order() {
    let cfg = config(
        r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},"outputs":[
        {"output":1,"kind":"analog","target":{"hook":{"id":"air"}}},
        {"output":2,"kind":"digital","target":{"hook":{"id":"relay"}}}]}"#,
    );
    let job = format!(
        "{LASER_HEAD}G1 X1 Y0 S500 F6000\nM65 P2\nM68 E1 Q0\nG0 X2 Y0\nG1 X3 Y0 S500\nM5\nM2\n"
    );
    let got = translate(&job, "laser-grbl", Some(&cfg)).unwrap();
    let relay = got.find("(curvyo addon relay 0)").expect("relay marker");
    let air = got.find("(curvyo addon air 0)").expect("air marker");
    assert!(relay < air, "the file has M65 P2 before M68 E1:\n{got}");
}

/// Defect probe: a change the translation reports as a hook use (`Translation.hooks`) is written.
#[test]
fn s2_c3_every_reported_hook_use_has_its_marker_in_the_text() {
    let cfg = config(
        r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},"outputs":[
        {"output":1,"kind":"analog","target":{"hook":{"id":"air"}}}]}"#,
    );
    let job = format!("{LASER_HEAD}M68 E1 Q50\nG1 X1 Y0 S500 F6000\nM68 E1 Q0\nM5\nM2\n");
    let t = write_dialect(
        &parse(&job).unwrap(),
        "laser-grbl",
        &Facts::default(),
        &Setup {
            config: Some(&cfg),
            tools: &[],
            z_travel: None,
        },
    )
    .unwrap();
    assert_eq!(t.hooks.len(), 2);
    assert_eq!(
        t.text.matches("(curvyo addon air ").count(),
        t.hooks.len(),
        "hook uses reported but not all written:\n{}",
        t.text
    );
}

/// Round 2, fix 1 of D3: the trailing change of a job is written once, with the end, whole text.
#[test]
fn s2_c3_r2_a_trailing_air_change_is_written_with_the_end_whole_text() {
    let cfg = config(
        r#"{"format":2,"laser":{"dialect":"laser-grbl","air":{"output":{"output":1,"default_flow_pct":50}}},"outputs":[
        {"output":1,"kind":"analog","target":{"hook":{"id":"air"}}}]}"#,
    );
    let job = format!("{LASER_HEAD}M68 E1 Q50\nG1 X1 Y0 S500 F6000\nM68 E1 Q0\nM5\nM2\n");
    let got = translate(&job, "laser-grbl", Some(&cfg)).unwrap();
    let marks: Vec<&str> = got
        .lines()
        .filter(|l| l.starts_with("(curvyo addon") || l.starts_with("G4"))
        .collect();
    assert_eq!(
        marks,
        [
            "G4 P0",
            "(curvyo addon air 50)",
            "G4 P0",
            "(curvyo addon air 0)"
        ],
        "{got}"
    );
}

/// Round 2, open item 3 of the fix report: a hook switch right after a tool change in a mill job
/// must not be written before the change. The translation may refuse (the change after the first
/// move is not translatable yet); if it is written, the order of the file holds.
#[test]
fn s2_c3_r2_a_switch_after_a_tool_change_is_not_written_before_it() {
    let cfg = mill_cfg("mill-grbl");
    let job = "(curvyo canonical 1 spindle)\nG21 G90 G17 G94\nM3 S12000\nG0 Z5\nG0 X10 Y10\n\
               T2 M6\nM62 P2\nG0 X20 Y10\nM63 P2\nG0 Z5\nM5\nM2\n";
    if let Ok(got) = translate(job, "mill-grbl", Some(&cfg)) {
        let change = got.find("M6").or_else(|| got.find("T2"));
        let relay = got.find("(curvyo addon relay 100)");
        if let (Some(c), Some(r)) = (change, relay) {
            assert!(
                c < r,
                "the switch is written before the tool change:\n{got}"
            );
        }
    }
}
