//! Acceptance tests of bkdk slice 1, step 4 (the translator from canonical text to one dialect's
//! text, with its line map and the kinds' defaults). Written from `specs/bkdk-canonical-machine-interface`
//! `specification.md` S1-C10, S1-C13 to S1-C18 and `adrs.md` C20, and from ADR bw87 and ADR g155,
//! as black-box tests of the public translator. Goldens are the fixtures of `tests/fixtures/canonical`.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::fs;
use std::path::PathBuf;

use machine_formats_core::gcode::canonical::{
    Facts, Reader, Refusal, Translation, parse, write_dialect,
};
use machine_formats_core::laser::AirDrive;

/// The twelve `mill-` keys (`all_words` and `hello_mill` have one golden per key).
const MILL_KEYS: [&str; 12] = [
    "mill-duet",
    "mill-generic",
    "mill-grbl",
    "mill-grblhal",
    "mill-grblm3",
    "mill-grblstm",
    "mill-linuxcnc",
    "mill-mach3",
    "mill-mach4",
    "mill-masso",
    "mill-smoothie",
    "mill-uccnc",
];

const SPINDLE_HEAD: &str = "(curvyo canonical 1 spindle)\nG21\nG90\nG17\nG94\n";
const LASER_HEAD: &str = "(curvyo canonical 1 laser)\nG21\nG90\nG17\nG94\n";

fn fixture_path(name: &str) -> PathBuf {
    [
        env!("CARGO_MANIFEST_DIR"),
        "tests",
        "fixtures",
        "canonical",
        name,
    ]
    .iter()
    .collect()
}

fn fixture(name: &str) -> String {
    let path = fixture_path(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn fixture_exists(name: &str) -> bool {
    fixture_path(name).exists()
}

fn translate(text: &str, key: &str, facts: &Facts) -> Result<Translation, Refusal> {
    let parsed = parse(text)?;
    write_dialect(
        &parsed,
        key,
        facts,
        &machine_formats_core::gcode::canonical::Setup::default(),
    )
}

/// The `.map` golden: one line per output line, the block line or `-` for none (ADR bw87 decision 8).
fn golden_map(text: &str) -> Vec<u32> {
    text.lines()
        .map(|l| {
            let l = l.trim();
            if l == "-" {
                0
            } else {
                l.parse()
                    .unwrap_or_else(|_| panic!("map golden line {l:?} is neither a number nor -"))
            }
        })
        .collect()
}

fn assert_lines_equal(actual: &str, golden: &str, what: &str) {
    let a: Vec<&str> = actual.lines().collect();
    let g: Vec<&str> = golden.lines().collect();
    if a != g {
        let first = a.iter().zip(g.iter()).position(|(x, y)| x != y);
        panic!(
            "{what}: output differs from golden ({} vs {} lines), first difference at line {:?}\n  got:    {:?}\n  golden: {:?}",
            a.len(),
            g.len(),
            first.map(|i| i + 1),
            first.and_then(|i| a.get(i)),
            first.and_then(|i| g.get(i)),
        );
    }
}

/// 1-based line of the first line of `src` for which `pred` holds.
fn line_of(src: &str, pred: impl Fn(&str) -> bool) -> u32 {
    let i = src
        .lines()
        .position(pred)
        .unwrap_or_else(|| panic!("no line matches in the test program"));
    u32::try_from(i + 1).expect("line fits u32")
}

/// The value of the first token starting with `letter` on `line` (`S500` gives 500).
fn word_value(line: &str, letter: char) -> Option<f64> {
    line.split_whitespace().find_map(|t| {
        let mut chars = t.chars();
        if chars.next() == Some(letter) {
            chars.as_str().parse::<f64>().ok()
        } else {
            None
        }
    })
}

fn has_token(text: &str, token: &str) -> bool {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('('))
        .any(|l| l.split_whitespace().any(|t| t == token))
}

fn count_token(text: &str, token: &str) -> usize {
    text.lines()
        .filter(|l| !l.trim_start().starts_with('('))
        .map(|l| l.split_whitespace().filter(|t| *t == token).count())
        .sum()
}

/// The laser `S` in effect where the line with `X` equal to `x` is written: `S` is modal (S1-C7),
/// so the value is the last `S` before that line.
fn s_in_effect_at(text: &str, x: f64) -> Option<f64> {
    let mut s = None;
    for line in text.lines() {
        if let Some(v) = word_value(line, 'S') {
            s = Some(v);
        }
        if word_value(line, 'X') == Some(x) {
            return s;
        }
    }
    None
}

fn spindle_program(middle: &str) -> String {
    format!("{SPINDLE_HEAD}M3 S1000\nG0 Z5\nG0 X5 Y5\n{middle}G0 Z5\nM5\nM2\n")
}

fn laser_program(middle: &str) -> String {
    format!("{LASER_HEAD}M3 S0\nG0 X0 Y0\n{middle}M5\nM2\n")
}

// ---------------------------------------------------------------------------------------------
// S1-C10: all_words parses, translates to every dialect that has the words, refuses by name
// ---------------------------------------------------------------------------------------------

#[test]
fn s1_c10_all_words_parses() {
    let src = fixture("all_words.ngc");
    parse(&src).unwrap_or_else(|r| panic!("all_words.ngc must parse: line {} {}", r.line, r.word));
}

#[test]
fn s1_c10_all_words_each_key_has_a_golden_or_a_refusal_by_name() {
    let src = fixture("all_words.ngc");
    let facts = Facts::default();
    let mut refusing = Vec::new();
    for key in MILL_KEYS {
        let golden = format!("all_words.{key}.gcode");
        let map = format!("all_words.{key}.map");
        let refusal_file = format!("all_words.{key}.txt");
        match translate(&src, key, &facts) {
            Ok(t) => {
                assert!(
                    fixture_exists(&golden),
                    "{key}: translated but no golden {golden}"
                );
                assert_lines_equal(&t.text, &fixture(&golden), &format!("all_words {key}"));
                assert_eq!(
                    t.line_map,
                    golden_map(&fixture(&map)),
                    "all_words {key}: line map"
                );
                assert!(
                    has_token(&t.text, "G54"),
                    "{key}: G54 of the program is written (S1-C10)"
                );
            }
            Err(r) => {
                refusing.push(key);
                assert!(
                    fixture_exists(&refusal_file),
                    "{key}: refused ({}) but no refusal golden {refusal_file}",
                    refusal_text(&r)
                );
                let txt = fixture(&refusal_file);
                assert!(
                    txt.contains(&format!("Line {}: {}", r.line, r.word)),
                    "{key}: refusal {:?} must name line and word as the golden {refusal_file} does",
                    refusal_text(&r)
                );
                assert!(
                    txt.contains(key),
                    "{key}: the refusal golden must name the dialect"
                );
                assert!(
                    refusal_text(&r).contains(key),
                    "{key}: refusal must name the dialect (S1-C13): {:?}",
                    refusal_text(&r)
                );
                let line = r.line;
                assert!(line >= 1, "{key}: refusal line is 1-based");
            }
        }
    }
    assert_eq!(MILL_KEYS.len(), 12);
    let with_golden: Vec<&str> = MILL_KEYS
        .into_iter()
        .filter(|k| fixture_exists(&format!("all_words.{k}.gcode")))
        .collect();
    assert_eq!(
        refusing.len() + with_golden.len(),
        12,
        "every key has exactly one of a translation golden or a refusal golden"
    );
}

fn refusal_text(r: &Refusal) -> String {
    r.text(Reader::Connector)
}

#[test]
fn s1_c10_all_words_outputs_are_refused_on_every_key_at_the_first_output() {
    let src = fixture("all_words_outputs.ngc");
    // The first line that writes an output word (M62 to M65, M67, M68), 1-based.
    let expected = line_of(&src, |l| {
        l.split_whitespace().any(|t| {
            matches!(t, "M62" | "M63" | "M64" | "M65" | "M67" | "M68")
                || (t.starts_with("M6")
                    && t[2..]
                        .parse::<u32>()
                        .is_ok_and(|n| (62..=65).contains(&n) || n == 67 || n == 68))
        })
    });
    for key in MILL_KEYS {
        match translate(&src, key, &Facts::default()) {
            Ok(_) => panic!("{key}: outputs must be refused until slice 2 maps them (S1-C10)"),
            Err(r) => {
                assert_eq!(r.line, expected, "{key}: first refusal line");
                let text = refusal_text(&r);
                assert!(
                    text.contains("is not mapped on this machine"),
                    "{key}: wording of the output refusal: {text:?}"
                );
            }
        }
    }
}

#[test]
fn s1_c10_g54_is_written_only_when_the_program_selects_it() {
    let without = spindle_program("");
    let with = format!("{SPINDLE_HEAD}G54\nM3 S1000\nG0 Z5\nG0 X5 Y5\nG0 Z5\nM5\nM2\n");
    let facts = Facts::default();
    let t = translate(&without, "mill-grbl", &facts)
        .expect("pocket-like program translates on mill-grbl");
    assert!(
        !has_token(&t.text, "G54"),
        "no G54 in the program, so the text selects no offset"
    );
    let t = translate(&with, "mill-grbl", &facts).expect("program with G54 translates");
    assert!(
        has_token(&t.text, "G54"),
        "the program's G54 is written into the dialect text"
    );
}

// ---------------------------------------------------------------------------------------------
// S1-C18: hello_mill translates to each of the twelve keys, line for line, with its line map
// ---------------------------------------------------------------------------------------------

#[test]
fn s1_c18_hello_mill_each_key_equals_its_golden_text_and_map() {
    let src = fixture("hello_mill.ngc");
    for key in MILL_KEYS {
        let t = translate(&src, key, &Facts::default())
            .unwrap_or_else(|r| panic!("hello_mill must translate to {key}: {}", refusal_text(&r)));
        assert_lines_equal(
            &t.text,
            &fixture(&format!("hello_mill.{key}.gcode")),
            &format!("hello_mill {key}"),
        );
        assert_eq!(
            t.line_map,
            golden_map(&fixture(&format!("hello_mill.{key}.map"))),
            "hello_mill {key}: line map"
        );
    }
}

#[test]
fn s1_c18_line_map_has_one_entry_per_output_line_and_names_real_lines() {
    let src = fixture("hello_mill.ngc");
    let src_lines: Vec<&str> = src.lines().collect();
    for key in MILL_KEYS {
        let t = translate(&src, key, &Facts::default()).expect("translates");
        assert_eq!(
            t.line_map.len(),
            t.text.lines().count(),
            "{key}: one map entry per output line"
        );
        for (i, &block) in t.line_map.iter().enumerate() {
            if block == 0 {
                continue;
            }
            let named = src_lines.get(block as usize - 1).unwrap_or_else(|| {
                panic!(
                    "{key}: output line {} names line {block}, past the source",
                    i + 1
                )
            });
            assert!(
                !named.trim().is_empty(),
                "{key}: output line {} names blank source line {block}",
                i + 1
            );
        }
    }
}

#[test]
fn s1_c18_hello_mill_is_the_same_with_crlf_and_without_a_final_newline() {
    let src = fixture("hello_mill.ngc");
    let facts = Facts::default();
    let base = translate(&src, "mill-grbl", &facts).expect("translates");
    let crlf =
        translate(&src.replace('\n', "\r\n"), "mill-grbl", &facts).expect("CR LF is read as LF");
    assert_eq!(crlf.text, base.text, "CR LF gives the same text");
    assert_eq!(
        crlf.line_map, base.line_map,
        "CR LF gives the same line map"
    );
    let no_newline =
        translate(src.trim_end(), "mill-grbl", &facts).expect("no final newline translates");
    assert_eq!(
        no_newline.text, base.text,
        "no final newline gives the same text"
    );
}

// ---------------------------------------------------------------------------------------------
// S1-C13: laser S scaling, M3/M4 S0, air assist, M7 refused, spindle M3/M4/M7/M8/M9 by dialect
// ---------------------------------------------------------------------------------------------

#[test]
fn s1_c13_laser_s_is_per_mille_scaled_to_the_controller_maximum() {
    let src = laser_program("G1 X10 Y0 S1000 F6000\nG1 X20 Y0 S500 F6000\n");
    let at_1000 = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 1000,
            air: None,
        },
    )
    .expect("translates");
    assert_eq!(
        s_in_effect_at(&at_1000.text, 20.0),
        Some(500.0),
        "500 per mille of 1000"
    );
    let at_100 = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 100,
            air: None,
        },
    )
    .expect("translates");
    assert_eq!(
        s_in_effect_at(&at_100.text, 20.0),
        Some(50.0),
        "500 per mille of 100"
    );
    assert_eq!(
        s_in_effect_at(&at_100.text, 10.0),
        Some(100.0),
        "1000 per mille is the maximum"
    );
}

#[test]
fn s1_c13_laser_m3_arms_constant_and_m4_dynamic_power() {
    let constant = translate(
        &laser_program("G1 X10 Y0 S500 F6000\n"),
        "laser-grbl",
        &Facts::default(),
    )
    .expect("M3 S0 translates");
    assert!(has_token(&constant.text, "M3"), "M3 S0 arms constant power");
    let dynamic_src = format!("{LASER_HEAD}M4 S0\nG0 X0 Y0\nG1 X10 Y0 S500 F6000\nM5\nM2\n");
    let dynamic =
        translate(&dynamic_src, "laser-grbl", &Facts::default()).expect("M4 S0 translates");
    assert!(has_token(&dynamic.text, "M4"), "M4 S0 arms dynamic power");
}

#[test]
fn s1_c13_laser_m7_is_refused_with_its_line() {
    let src = laser_program("M7\nG1 X10 Y0 S500 F6000\n");
    let expected = line_of(&src, |l| l.split_whitespace().any(|t| t == "M7"));
    let r =
        translate(&src, "laser-grbl", &Facts::default()).expect_err("M7 in a laser job is refused");
    assert_eq!(r.line, expected, "the M7 line");
    assert!(
        refusal_text(&r).contains("M7"),
        "the refusal names the word: {}",
        refusal_text(&r)
    );
}

#[test]
fn s1_c13_laser_air_assist_golden_without_a_pump_and_with_one() {
    let no_pump = translate(&fixture("air_no_pump.ngc"), "laser-grbl", &Facts::default())
        .unwrap_or_else(|r| panic!("air_no_pump translates: {}", refusal_text(&r)));
    assert_lines_equal(
        &no_pump.text,
        &fixture("air_no_pump.laser-grbl.gcode"),
        "air_no_pump laser-grbl",
    );
    // The golden writes `M67 E3 Q50`: the analog drive on output 3 (ADR bw87 decision 4).
    let pump = Facts {
        s_max: 1000,
        air: Some(AirDrive::Analog { output: 3 }),
    };
    let with = translate(&fixture("air_pump.ngc"), "laser-grbl", &pump)
        .unwrap_or_else(|r| panic!("air_pump translates: {}", refusal_text(&r)));
    assert_lines_equal(
        &with.text,
        &fixture("air_pump.laser-grbl.gcode"),
        "air_pump laser-grbl",
    );
}

#[test]
fn s1_c13_spindle_coolant_m8_and_m9_translate_on_grbl() {
    let src = spindle_program("M8\nG1 Z-1 F300\nM9\n");
    let t = translate(&src, "mill-grbl", &Facts::default())
        .unwrap_or_else(|r| panic!("M8/M9 are flood and off on mill-grbl: {}", refusal_text(&r)));
    assert!(
        has_token(&t.text, "M8"),
        "M8 (flood) is written on mill-grbl"
    );
    assert!(has_token(&t.text, "M9"), "M9 (off) is written on mill-grbl");
}

#[test]
fn s1_c13_spindle_coolant_on_a_dialect_without_it_is_refused_by_name_never_dropped() {
    let src = spindle_program("M8\nG1 Z-1 F300\nM9\n");
    let expected = line_of(&src, |l| l.split_whitespace().any(|t| t == "M8"));
    for key in MILL_KEYS {
        match translate(&src, key, &Facts::default()) {
            Ok(t) => assert!(
                has_token(&t.text, "M8"),
                "{key}: an accepted M8 is written, never dropped"
            ),
            Err(r) => {
                let text = refusal_text(&r);
                assert!(
                    text.contains(key),
                    "{key}: refusal names the dialect: {text:?}"
                );
                assert!(
                    text.contains("M8"),
                    "{key}: refusal names the word: {text:?}"
                );
                assert_eq!(r.line, expected, "{key}: refusal names the M8 line");
            }
        }
    }
}

#[test]
fn s1_c13_spindle_m4_on_a_dialect_without_it_is_refused_never_dropped() {
    let src = format!("{SPINDLE_HEAD}M4 S800\nG0 Z5\nG0 X5 Y5\nG1 Z-1 F300\nG0 Z5\nM5\nM2\n");
    let expected = line_of(&src, |l| l.split_whitespace().any(|t| t == "M4"));
    for key in MILL_KEYS {
        match translate(&src, key, &Facts::default()) {
            Ok(t) => assert!(
                has_token(&t.text, "M4"),
                "{key}: M4 is written, never dropped"
            ),
            Err(r) => {
                let text = refusal_text(&r);
                assert!(text.contains(key) && text.contains("M4"), "{key}: {text:?}");
                assert_eq!(r.line, expected, "{key}: the M4 line");
            }
        }
    }
}

#[test]
fn s1_c13_spindle_rpm_and_direction_are_written() {
    let src = format!("{SPINDLE_HEAD}M4 S800\nG0 Z5\nG0 X5 Y5\nG1 Z-1 F300\nG0 Z5\nM5\nM2\n");
    let t = translate(&src, "mill-grbl", &Facts::default()).expect("translates on mill-grbl");
    let spindle = t
        .text
        .lines()
        .find(|l| l.split_whitespace().any(|x| x.starts_with("M4")))
        .expect("an M4 line");
    assert_eq!(
        word_value(spindle, 'S'),
        Some(800.0),
        "S is rpm in a spindle job"
    );
}

// ---------------------------------------------------------------------------------------------
// S1-C14: a G98 G83 or G98 G81 hole gets the cycle once on canned dialects, expanded moves otherwise
// ---------------------------------------------------------------------------------------------

fn canned_holes() -> String {
    format!(
        "{SPINDLE_HEAD}M3 S1000\nG0 Z10\nG0 X5 Y5\nG98 G81 X10 Y10 Z-5 R2 F200\nX20 Y10\nX30 Y10\nG0 Z10\nM5\nM2\n"
    )
}

#[test]
fn s1_c14_linuxcnc_gets_the_cycle_once_and_the_holes_after_it_modal() {
    let t = translate(&canned_holes(), "mill-linuxcnc", &Facts::default())
        .unwrap_or_else(|r| panic!("holes translate on linuxcnc: {}", refusal_text(&r)));
    assert_eq!(
        count_token(&t.text, "G81") + count_token(&t.text, "G83"),
        1,
        "one cycle word"
    );
    let g81 = t
        .text
        .lines()
        .find(|l| l.split_whitespace().any(|x| x == "G81" || x == "G83"))
        .expect("the cycle line");
    // G98 returns to the initial plane: the Z the tool stood at before the first hole (10, above
    // R 2), so the cycle line carries G98 and the program's own R.
    assert!(
        g81.split_whitespace().any(|x| x == "G98"),
        "the cycle returns to the initial Z (G98): {g81}"
    );
}

#[test]
fn s1_c14_grbl_without_canned_cycles_gets_expanded_moves_to_the_same_depth() {
    let t = translate(&canned_holes(), "mill-grbl", &Facts::default())
        .unwrap_or_else(|r| panic!("holes translate on grbl: {}", refusal_text(&r)));
    assert!(
        !has_token(&t.text, "G81") && !has_token(&t.text, "G83"),
        "no canned cycle on grbl"
    );
    let plunges = t
        .text
        .lines()
        .filter(|l| l.split_whitespace().any(|x| x == "Z-5"))
        .count();
    assert!(
        plunges >= 3,
        "each of the three holes plunges to Z-5, found {plunges}"
    );
    let returns = t
        .text
        .lines()
        .filter(|l| l.split_whitespace().any(|x| x == "Z10"))
        .count();
    assert!(
        returns >= 3,
        "each hole returns to the Z of 10 before it, found {returns}"
    );
}

#[test]
fn s1_c14_hole_with_r_at_or_below_z_is_refused_at_its_line() {
    let src = format!(
        "{SPINDLE_HEAD}M3 S1000\nG0 Z10\nG0 X5 Y5\nG98 G81 X10 Y10 Z-5 R-6 F200\nG0 Z10\nM5\nM2\n"
    );
    let expected = line_of(&src, |l| l.contains("R-6"));
    let r = translate(&src, "mill-linuxcnc", &Facts::default()).expect_err("R below Z is refused");
    assert_eq!(r.line, expected, "the hole line");
}

// ---------------------------------------------------------------------------------------------
// S1-C15 to S1-C17: raster lines, merged dark stretches, refused and unmarked blocks
// ---------------------------------------------------------------------------------------------

#[test]
fn s1_c15_raster_line_goldens_for_maximum_255_and_1000() {
    let src = fixture("raster_line.ngc");
    let at_255 = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .unwrap_or_else(|r| panic!("raster line at 255: {}", refusal_text(&r)));
    assert_lines_equal(
        &at_255.text,
        &fixture("raster_line.laser-grbl.s255.gcode"),
        "raster_line s255",
    );
    assert_eq!(
        at_255.line_map,
        golden_map(&fixture("raster_line.laser-grbl.s255.map")),
        "raster_line s255: line map"
    );
    let at_1000 = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 1000,
            air: None,
        },
    )
    .unwrap_or_else(|r| panic!("raster line at 1000: {}", refusal_text(&r)));
    assert_lines_equal(
        &at_1000.text,
        &fixture("raster_line.laser-grbl.s1000.gcode"),
        "raster_line s1000",
    );
}

#[test]
fn s1_c15_merged_raster_lines_name_their_block_once_in_the_map() {
    let src = fixture("raster_line.ngc");
    let t = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .expect("translates");
    let marker = line_of(&src, |l| l.starts_with("(curvyo raster"));
    let count: u32 = src
        .lines()
        .find(|l| l.starts_with("(curvyo raster"))
        .and_then(|l| {
            l.trim_start_matches("(curvyo raster ")
                .trim_end_matches(')')
                .parse()
                .ok()
        })
        .expect("marker carries its block count");
    // One raster instruction is the marker and its N stretch lines (ADR bw87 decision 3), so every
    // stretch line of the merged output names the marker's line.
    assert!(count >= 1, "the marker counts its blocks");
    let out: Vec<&str> = t.text.lines().collect();
    let stretch_maps: Vec<u32> = out
        .iter()
        .zip(t.line_map.iter())
        .filter(|(l, _)| l.starts_with("G1") && word_value(l, 'S').is_some())
        .map(|(_, &b)| b)
        .collect();
    assert!(
        !stretch_maps.is_empty(),
        "the raster output has stretch lines"
    );
    for b in stretch_maps {
        assert_eq!(
            b, marker,
            "a stretch line names the raster block (its marker line {marker}), got {b}"
        );
    }
}

#[test]
fn s1_c16_grey_raster_dark_stretch_is_s0_under_m4_and_m5_under_m3() {
    let m4 = translate(
        &fixture("raster_grey_m4.ngc"),
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .expect("m4 translates");
    assert_lines_equal(
        &m4.text,
        &fixture("raster_grey_m4.laser-grbl.s255.gcode"),
        "raster_grey_m4",
    );
    assert!(
        m4.text
            .lines()
            .any(|l| l.starts_with("G1") && word_value(l, 'S') == Some(0.0)),
        "under M4 a dark stretch is G1 ... S0"
    );
    let m3 = translate(
        &fixture("raster_grey_m3.ngc"),
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .expect("m3 translates");
    assert_lines_equal(
        &m3.text,
        &fixture("raster_grey_m3.laser-grbl.s255.gcode"),
        "raster_grey_m3",
    );
    assert!(has_token(&m3.text, "M5"), "under M3 a dark stretch is M5");
}

#[test]
fn s1_c17_unmarked_blocks_translate_one_to_one() {
    let t = translate(
        &fixture("raster_unmarked.ngc"),
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .unwrap_or_else(|r| panic!("unmarked blocks translate: {}", refusal_text(&r)));
    assert_lines_equal(
        &t.text,
        &fixture("raster_unmarked.laser-grbl.s255.gcode"),
        "raster_unmarked",
    );
}

#[test]
fn s1_c17_a_zero_block_marker_is_refused_at_its_line() {
    let src = laser_program("(curvyo raster 0)\nG1 X1 Y0 S500 F6000\n");
    let expected = line_of(&src, |l| l.starts_with("(curvyo raster 0)"));
    let r = translate(&src, "laser-grbl", &Facts::default()).expect_err("raster 0 is refused");
    assert_eq!(r.line, expected, "the marker line");
}

#[test]
fn s1_c17_a_marked_raster_that_is_not_straight_is_refused_at_the_marker() {
    let src =
        laser_program("(curvyo raster 3)\nG1 X1 Y1 S500 F6000\nG1 X2 Y2 S500\nG1 X3 Y0 S500\n");
    let expected = line_of(&src, |l| l.starts_with("(curvyo raster 3)"));
    let r = translate(&src, "laser-grbl", &Facts::default()).expect_err("not straight is refused");
    assert_eq!(r.line, expected, "the marker line");
}

// ---------------------------------------------------------------------------------------------
// Edge cases a maker would hit: wrong key, mode mismatch, an empty program
// ---------------------------------------------------------------------------------------------

#[test]
fn edge_unknown_key_is_refused_by_name_and_does_not_panic() {
    let r = translate(&fixture("hello_mill.ngc"), "mill-nope", &Facts::default())
        .expect_err("an unknown dialect key is refused");
    assert!(
        refusal_text(&r).contains("mill-nope"),
        "{}",
        refusal_text(&r)
    );
}

#[test]
fn edge_mode_mismatch_is_refused_in_both_directions() {
    let spindle_with_laser_key =
        translate(&fixture("hello_mill.ngc"), "laser-grbl", &Facts::default());
    assert!(
        spindle_with_laser_key.is_err(),
        "a spindle job with a laser key is refused"
    );
    let laser_with_mill_key =
        translate(&fixture("raster_line.ngc"), "mill-grbl", &Facts::default());
    assert!(
        laser_with_mill_key.is_err(),
        "a laser job with a mill key is refused"
    );
}

#[test]
fn edge_header_and_end_only_program_is_translated_or_refused_without_panic() {
    // A spindle job with no motion and no M3 S: translated or refused, never a panic, and a
    // translation's map has one entry per output line.
    let src = "(curvyo canonical 1 spindle)\nM2\n";
    match translate(src, "mill-grbl", &Facts::default()) {
        Ok(t) => assert_eq!(
            t.line_map.len(),
            t.text.lines().count(),
            "map and text agree on an empty program"
        ),
        Err(r) => assert!(
            r.line >= 1,
            "a refusal of an empty program names a line: {}",
            refusal_text(&r)
        ),
    }
}

#[test]
fn edge_laser_s_above_the_controller_maximum_is_never_written_above_it() {
    let src = laser_program("G1 X10 Y0 S1000 F6000\n");
    let t = translate(
        &src,
        "laser-grbl",
        &Facts {
            s_max: 255,
            air: None,
        },
    )
    .expect("translates");
    for line in t.text.lines() {
        if let Some(s) = word_value(line, 'S') {
            assert!(s <= 255.0, "S {s} above the maximum 255 in {line:?}");
        }
    }
}
