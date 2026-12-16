use super::*;
use crate::machine_profile::FeedRate;
use crate::test_ramp::{RampRequest, ramp_recipe};
use crate::test_recipe::RecipeDefaults;

/// The golden file, compiled in: this crate reads no file, also not in its unit tests.
const GOLDEN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/output/laser_power_ramp.nc"
));

fn recipe(count: u8, first: f64, last: f64) -> TestRecipe {
    let defaults = RecipeDefaults {
        max_feed: FeedRate::new(6000).unwrap(),
        set: None,
        spot: None,
    };
    let request = RampRequest {
        first_pct: first,
        last_pct: last,
        count,
        speed: FeedRate::new(3000).unwrap(),
        limit_pct: 100.0,
    };
    ramp_recipe(&request, &defaults).unwrap().recipe
}

#[test]
fn s12_c03_the_ramp_job_matches_its_golden() {
    assert_eq!(ramp_job(&recipe(10, 5.0, 50.0), 1000, 2.0).unwrap(), GOLDEN);
}

#[test]
fn s12_c03_each_square_has_its_own_s_laser_mode_and_a_final_m5() {
    let text = ramp_job(&recipe(4, 10.0, 40.0), 255, 2.0).unwrap();
    let lines: Vec<&str> = text.lines().filter(|l| !l.starts_with(';')).collect();
    let s: Vec<u32> = lines
        .iter()
        .filter(|l| l.starts_with("G1"))
        .filter_map(|l| l.split(" S").nth(1))
        .filter_map(|n| n.parse().ok())
        .collect();
    assert_eq!(s, [26, 51, 77, 102]);
    assert!(s.windows(2).all(|w| w[0] < w[1]), "ascending");
    assert!(s.iter().all(|&n| n <= 255));
    assert!(lines.contains(&"M4 S0") && !text.contains("M3"));
    let n = lines.len();
    assert_eq!(&lines[n - 3..], ["M5", "S0", "G90"]);
    // Only the first side of a square carries S; every travel between squares is G0.
    assert_eq!(lines.iter().filter(|l| l.starts_with("G0")).count(), 3);
}

#[test]
fn s12_c02_s_never_exceeds_the_maximum_and_bad_input_writes_nothing() {
    let text = ramp_job(&recipe(3, 50.0, 100.0), 1000, 0.0).unwrap();
    assert!(text.contains("S1000") && !text.contains("S1001"));
    assert_eq!(
        ramp_job(&recipe(3, 5.0, 50.0), 0, 2.0),
        Err(RampJobError::SMax)
    );
    for gap in [f64::NAN, -1.0, f64::INFINITY] {
        assert_eq!(
            ramp_job(&recipe(3, 5.0, 50.0), 1000, gap),
            Err(RampJobError::Gap)
        );
    }
    let defaults = RecipeDefaults {
        max_feed: FeedRate::new(6000).unwrap(),
        set: None,
        spot: None,
    };
    assert_eq!(
        ramp_job(&TestRecipe::new(&defaults), 1000, 2.0),
        Err(RampJobError::NotARamp)
    );
}

#[test]
fn the_ramp_is_only_written_for_a_machine_in_laser_mode() {
    let ramp = recipe(3, 5.0, 50.0);
    assert_eq!(
        ramp_job_on(&ramp, 1000, 2.0, Some(true)),
        ramp_job(&ramp, 1000, 2.0)
    );
    for mode in [Some(false), None] {
        assert_eq!(
            ramp_job_on(&ramp, 1000, 2.0, mode),
            Err(RampJobError::LaserMode),
            "{mode:?}"
        );
    }
}

/// SPIKE (bkdk stage 1): the ramp's squares as a canonical program through the extracted laser
/// writer, against `ramp_job`. Prints both texts side by side; asserts the classified diff.
#[test]
fn spike_ramp_through_the_canonical_writer() {
    use machine_formats_core::program::{
        Axes, ChangeNumbers, Instruction, JobMode, MachineConfig, Mm, MmMin, PerMille, Positioning,
        Program,
    };
    for (count, first, last, s_max) in [
        (10, 5.0, 50.0, 1000_u16),
        (4, 10.0, 40.0, 255),
        (7, 1.0, 9.0, 255),
    ] {
        let r = recipe(count, first, last);
        let gap = 2.0;
        let old = ramp_job(&r, u32::from(s_max), gap).unwrap();
        let columns = r.axis(Side::Columns);
        let cell = r.cell().as_mm();
        let speed = f64::from(r.cell_values(0, 0).settings.speed.get());
        let header = old
            .lines()
            .next()
            .unwrap()
            .trim_start_matches("; ")
            .to_owned();
        let mut body = vec![
            Instruction::SpindleOff,
            Instruction::LaserArm { dynamic: true },
        ];
        let (mut x, y) = (0.0, 0.0);
        for column in 0..columns.count() {
            // invariant: percent at most 100
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let power = PerMille((columns.value(column).number() * 10.0).round() as u16);
            for (px, py) in [(x + cell, y), (x + cell, y + cell), (x, y + cell), (x, y)] {
                body.push(Instruction::Feed {
                    to: Axes::xy(px, py),
                    feed: Some(MmMin(speed)),
                    power: Some(power),
                });
            }
            if column + 1 < columns.count() {
                x += cell + gap;
                body.push(Instruction::Traverse(Axes::xy(x, y)));
            }
        }
        body.push(Instruction::SpindleOff);
        body.push(Instruction::End);
        let program = Program {
            mode: JobMode::Laser,
            home: false,
            positioning: Positioning::RelativeFrom {
                x: Mm(0.0),
                y: Mm(0.0),
            },
            header: vec![header],
            body,
        };
        let config = MachineConfig {
            dialect: "grbl".to_owned(),
            change: ChangeNumbers {
                change_height: Mm(0.0),
                spin_up: 0.0,
                probe: None,
            },
            air: None,
            laser_s_max: s_max,
        };
        let new = String::from_utf8(machine_formats_core::laser::write(&program, &config)).unwrap();
        let s_old: Vec<&str> = old.lines().filter_map(|l| l.split(" S").nth(1)).collect();
        let s_new: Vec<&str> = new.lines().filter_map(|l| l.split(" S").nth(1)).collect();
        assert_eq!(s_old, s_new, "the same S per square");
        // What differs is spelling only, except the end: drop the no-op zero words of G91, the
        // added `G17` and the repeated modal `F`; then the old text has `S0` and `G90` more.
        let norm = |text: &str| -> Vec<String> {
            let mut seen_f = false;
            text.lines()
                .filter(|l| *l != "G17")
                .map(|l| {
                    let words: Vec<&str> = l
                        .split(' ')
                        .filter(|w| *w != "X0.000" && *w != "Y0.000")
                        .filter(|w| {
                            if w.starts_with('F') {
                                let keep = !seen_f;
                                seen_f = true;
                                keep
                            } else {
                                true
                            }
                        })
                        .collect();
                    words.join(" ")
                })
                .collect()
        };
        let (mut a, b) = (norm(&old), norm(&new));
        assert_eq!(a.split_off(a.len() - 2), ["S0", "G90"]);
        assert_eq!(a, b);
    }
}

/// SPIKE: the ramp's `s_of` (percent, rounded, at least 1) against the writer's `s_value` of the
/// power in per mille, over every percent in 0.01 steps.
#[test]
fn spike_ramp_s_rounding_against_s_value() {
    let mut differ = Vec::new();
    for s_max in [255_u16, 1000, 10000] {
        for k in 1..=10_000_u32 {
            let pct = f64::from(k) / 100.0;
            // invariant: percent at most 100
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let per_mille = (pct * 10.0).round() as u16;
            let old = s_of(pct, u32::from(s_max));
            let new = machine_formats_core::laser::s_value(per_mille, s_max);
            if old != new {
                differ.push((s_max, k, old, new));
            }
        }
    }
    let whole: Vec<_> = differ.iter().filter(|d| d.1 % 100 == 0).collect();
    let tenths: Vec<_> = differ.iter().filter(|d| d.1 % 10 == 0).collect();
    println!(
        "SPIKE s differ: {} of 30000; at whole percent {}; at tenths {:?}; first {:?}; whole {:?}",
        differ.len(),
        whole.len(),
        tenths,
        differ.iter().take(6).collect::<Vec<_>>(),
        whole.iter().take(6).collect::<Vec<_>>()
    );
}
