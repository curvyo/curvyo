//! `specs/3q0n-machine-setup-and-jog` slice 15 (S15-C4, C7 to C9, C11, C13, ADR eaet): the one
//! keep-out check in the toolpath and in the route, Raise over fixtures as a rewrite of rapids
//! only, its golden and the property test that parses what is written. `CURVYO_BLESS=1` rewrites
//! the golden.
#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::many_single_char_names)]

#[path = "support/round_trip.rs"]
mod round_trip;
use curvyo_cnc_core::{
    ChangerSetup, Clearance, CncJob, CrossKind, GcodeHeader, KeepOut, Level, MachineXy, MachineZ,
    MoveKind, Obstacle, OutputFormat, PathLeg, RaiseOver, RouteCheck, Tolerance, ToolChange, Top,
    Xyz, change_legs, crossings, raise_over_fixtures, route_check,
};
use curvyo_document_core::Length;
use round_trip::write_gcode;

use crate::changer_3q0n_s9::changer;
use crate::slice7_goldens::{drill_peck, golden, two_parts};

const H: f64 = 150.0;
const SAFE: f64 = 5.0;

fn lvl(z: f64) -> Level {
    Level::new(z).unwrap()
}

/// A fixture box in work coordinates.
fn fixture(id: &str, min: [f64; 2], max: [f64; 2], top: Top) -> KeepOut {
    KeepOut {
        id: id.into(),
        name: id.into(),
        footprint: vec![min, [max[0], min[1]], max, [min[0], max[1]]],
        top,
    }
}

/// The two parts' job: the rapid from the first part to the second runs along Y near 100 to 130.
fn job() -> (CncJob, Vec<curvyo_cnc_core::JobOperation>) {
    let ops = two_parts();
    (
        curvyo_cnc_core::build_job(&ops, Length::from_mm(H), Length::from_mm(SAFE)),
        ops,
    )
}

fn text(job: &CncJob, ops: &[curvyo_cnc_core::JobOperation]) -> String {
    text_in(job, ops, OutputFormat::Grbl)
}

fn text_in(job: &CncJob, ops: &[curvyo_cnc_core::JobOperation], format: OutputFormat) -> String {
    let safe = Length::from_mm(SAFE);
    let change = ToolChange::default_for(safe, Length::from_mm(60.0));
    let header = GcodeHeader {
        page: "Slice 15",
        tool: &ops[0].tool,
        safe,
        change: &change,
        program: &curvyo_library_core::ProgramLines::default(),
    };
    write_gcode(job, &header, format, job.runs[0].tool.rpm)
}

fn raise(keep: &[KeepOut], z_top: Option<f64>) -> RaiseOver<'_> {
    RaiseOver {
        keep_out: keep,
        clearance: Clearance::for_tool(1.5875),
        retract: lvl(SAFE),
        leave_drills: false,
        z_top: z_top.map(lvl),
    }
}

/// A wall between the two parts, X 65 to 85 over the whole depth of the page.
fn wall(top: Top) -> KeepOut {
    fixture("Clamp 1", [65.0, 0.0], [85.0, H], top)
}

fn legs_of(job: &CncJob) -> Vec<PathLeg> {
    let mut at = Xyz::new(0.0, 0.0, 0.0).unwrap();
    job.moves
        .iter()
        .map(|m| {
            let to = Xyz::new(m.to.x(), m.to.y(), m.to.z()).unwrap();
            let leg = PathLeg {
                from: at,
                to,
                arc: None,
                kind: if m.kind == MoveKind::Rapid {
                    CrossKind::Rapid
                } else {
                    CrossKind::Cut
                },
            };
            at = to;
            leg
        })
        .collect()
}

#[test]
fn s15_c07_a_rapid_over_a_known_height_hops_to_the_top_plus_the_clearance() {
    let (job, ops) = job();
    let keep = [wall(Top::Known(lvl(20.0)))];
    let raised = raise_over_fixtures(&job, &raise(&keep, Some(60.0)));
    assert!(raised.moves.len() > job.moves.len());
    let out = text(&raised, &ops);
    // Top 20 plus the 5 mm above: the hop is at Z 25.
    assert!(out.contains("Z25"), "{out}");
    golden("cnc_grbl_raise_over.nc", &out);
}

#[test]
fn s15_c07_only_rapids_are_added_and_every_cut_stays_as_it_was() {
    let (job, _) = job();
    let keep = [wall(Top::Known(lvl(20.0)))];
    let raised = raise_over_fixtures(&job, &raise(&keep, Some(60.0)));
    let cuts = |j: &CncJob| -> Vec<_> {
        j.moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid)
            .copied()
            .collect()
    };
    assert_eq!(cuts(&job), cuts(&raised));
    let originals: Vec<_> = job.moves.iter().collect();
    assert!(originals.iter().all(|m| raised.moves.contains(m)));
    assert_eq!(raised.runs.len(), job.runs.len());
}

#[test]
fn s15_c09_without_fixtures_or_with_none_crossed_the_output_is_byte_identical() {
    let (job, ops) = job();
    let plain = text(&job, &ops);
    assert_eq!(
        text(&raise_over_fixtures(&job, &raise(&[], Some(60.0))), &ops),
        plain
    );
    let far = [fixture("Far", [300.0, 300.0], [320.0, 320.0], Top::Unknown)];
    assert_eq!(
        text(&raise_over_fixtures(&job, &raise(&far, Some(60.0))), &ops),
        plain
    );
    // A high enough rapid is not a crossing: a retract above the top plus the clearance.
    let low = [wall(Top::Known(lvl(-30.0)))];
    assert_eq!(
        text(&raise_over_fixtures(&job, &raise(&low, Some(60.0))), &ops),
        plain
    );
}

#[test]
fn s15_c02_c07_an_unknown_height_lifts_to_the_top_of_the_z_travel_and_never_guesses() {
    let (job, ops) = job();
    let keep = [wall(Top::Unknown)];
    let out = text(&raise_over_fixtures(&job, &raise(&keep, Some(60.0))), &ops);
    assert!(out.contains("Z60"), "{out}");
    // Without a known top of the Z travel nothing is raised: the file is today's.
    let plain = text(&job, &ops);
    assert_eq!(
        text(&raise_over_fixtures(&job, &raise(&keep, None)), &ops),
        plain
    );
}

#[test]
fn s15_c07_a_raise_never_exceeds_the_top_of_the_z_travel() {
    let (job, ops) = job();
    let keep = [wall(Top::Known(lvl(80.0)))];
    let raised = raise_over_fixtures(&job, &raise(&keep, Some(30.0)));
    assert!(raised.moves.iter().all(|m| m.to.z() <= 30.0 + 1e-9));
    let out = text(&raised, &ops);
    assert!(out.contains("Z30") && !out.contains("Z85"), "{out}");
}

#[test]
fn s15_c05_a_cut_that_enters_a_keep_out_is_listed_and_never_moved() {
    let (job, _) = job();
    // A fixture over the first part's outline, 10 mm high: its cuts go below it.
    let keep = [fixture(
        "Clamp 2",
        [15.0, 90.0],
        [70.0, 140.0],
        Top::Known(lvl(10.0)),
    )];
    let found = crossings(
        &legs_of(&job),
        &keep,
        Clearance::for_tool(1.5875),
        Tolerance::DEFAULT,
    );
    assert!(found.iter().any(|c| c.kind == CrossKind::Cut), "{found:?}");
    assert!(found.iter().all(|c| c.id == "Clamp 2"));
    let raised = raise_over_fixtures(&job, &raise(&keep, Some(60.0)));
    let cuts = |j: &CncJob| -> Vec<_> {
        j.moves
            .iter()
            .filter(|m| m.kind != MoveKind::Rapid)
            .copied()
            .collect()
    };
    assert_eq!(
        cuts(&job),
        cuts(&raised),
        "a cut is flagged, never rewritten"
    );
}

/// A deterministic generator for the property test.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self, lo: f64, hi: f64) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        // The top 24 bits are exact in an f64.
        lo + (hi - lo) * (f64::from(u32::try_from(self.0 >> 40).unwrap()) / f64::from(1_u32 << 24))
    }
}

/// Every G0 of `gcode` with an XY change: its start and end (X, Y, Z), read independently of the
/// writer (absolute moves, modal words).
fn xy_rapids(gcode: &str) -> Vec<([f64; 3], [f64; 3])> {
    let mut at = [0.0_f64; 3];
    let mut rapid = false;
    let mut out = Vec::new();
    for line in gcode.lines() {
        let code = line.split(['(', ';']).next().unwrap().trim();
        let words: Vec<&str> = code.split_whitespace().collect();
        let Some(first) = words.first() else { continue };
        match *first {
            "G0" | "G00" => rapid = true,
            "G1" | "G01" | "G2" | "G3" => rapid = false,
            w if !w.starts_with(['X', 'Y', 'Z']) => continue,
            _ => {}
        }
        let mut to = at;
        for w in &words {
            let (axis, value) = w.split_at(1);
            let i = match axis {
                "X" => 0,
                "Y" => 1,
                "Z" => 2,
                _ => continue,
            };
            if let Ok(v) = value.parse::<f64>() {
                to[i] = v;
            }
        }
        if rapid && libm::hypot(to[0] - at[0], to[1] - at[1]) > 1e-9 {
            out.push((at, to));
        }
        at = to;
    }
    out
}

#[test]
fn s15_c08_no_written_xy_rapid_lies_inside_a_keep_out_below_its_top_plus_the_clearance() {
    let mut rng = Lcg(0x1503);
    let clearance = Clearance::for_tool(1.5875);
    let mut raised_any = false;
    for _ in 0..40 {
        let mut keep = Vec::new();
        for n in 0..3 {
            let (x, y) = (rng.next(0.0, 120.0), rng.next(0.0, 120.0));
            let (w, h) = (rng.next(4.0, 30.0), rng.next(4.0, 30.0));
            let top = if rng.next(0.0, 1.0) < 0.3 {
                Top::Unknown
            } else {
                Top::Known(lvl(rng.next(0.0, 40.0)))
            };
            keep.push(fixture(&format!("F{n}"), [x, y], [x + w, y + h], top));
        }
        let (job, ops) = job();
        let r = RaiseOver {
            keep_out: &keep,
            clearance,
            retract: lvl(SAFE),
            leave_drills: false,
            z_top: Some(lvl(70.0)),
        };
        // Every dialect writes the lifted job; each one's words are read the same way.
        for format in OutputFormat::ALL {
            let out = text_in(&raise_over_fixtures(&job, &r), &ops, format);
            raised_any |= out != text_in(&job, &ops, format);
            assert_clear(&out, &keep, clearance);
        }
    }
    assert!(raised_any, "the property is not vacuous");
}

/// Fails on any XY rapid of `out` inside a keep-out of `keep` below its top plus the clearance
/// (an unknown top: below the top of the Z travel, Z 70 here).
fn assert_clear(out: &str, keep: &[KeepOut], clearance: Clearance) {
    let side = clearance.side.get();
    for (a, b) in xy_rapids(out) {
        for k in keep {
            let (lo, hi) = (k.footprint[0], k.footprint[2]);
            let need = match k.top {
                Top::Known(t) => t.get() + clearance.above.get(),
                Top::Unknown => 70.0,
            };
            for step in 0..=400 {
                let t = f64::from(step) / 400.0;
                let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                let z = a[2] + (b[2] - a[2]) * t;
                // The keep-out is the footprint grown by a circle: the distance to the box.
                let dx = (lo[0] - p[0]).max(0.0).max(p[0] - hi[0]);
                let dy = (lo[1] - p[1]).max(0.0).max(p[1] - hi[1]);
                let inside = libm::hypot(dx, dy) < side - 0.02;
                assert!(
                    !(inside && z < need - 0.02),
                    "rapid {a:?} to {b:?} is inside {} at {p:?}, Z {z}\n{keep:?}\n{out}",
                    k.id
                );
            }
        }
    }
}

#[test]
fn s15_c08_a_canned_drill_cycle_is_left_alone_and_stays_flagged_never_shown_as_clear() {
    let ops = drill_peck();
    let job = curvyo_cnc_core::build_job(&ops, Length::from_mm(H), Length::from_mm(SAFE));
    // A wall across the whole bed, 20 mm high: every rapid between the holes crosses it.
    let keep = [fixture(
        "Clamp 1",
        [0.0, 0.0],
        [300.0, H],
        Top::Known(lvl(20.0)),
    )];
    let raise = |leave_drills| RaiseOver {
        leave_drills,
        ..raise(&keep, Some(60.0))
    };
    let canned = OutputFormat::ALL
        .into_iter()
        .find(|f| f.writes_canned_drills())
        .unwrap();
    // A canned writer takes the holes alone: the job as it is written is the job as checked, so
    // what the check calls crossing is what is in the file.
    let left = raise_over_fixtures(&job, &raise(true));
    assert_eq!(text_in(&left, &ops, canned), text_in(&job, &ops, canned));
    let found = crossings(
        &curvyo_cnc_core::toolpath_legs(&left),
        &keep,
        raise(true).clearance,
        Tolerance::DEFAULT,
    );
    assert!(
        found.iter().any(|c| c.kind == CrossKind::Rapid),
        "the rapids between the holes are not shown as clear"
    );
    // A dialect that writes the drill with plain moves has its rapids lifted.
    let plain = OutputFormat::ALL
        .into_iter()
        .find(|f| !f.writes_canned_drills())
        .unwrap();
    let lifted = raise_over_fixtures(&job, &raise(false));
    assert_ne!(text_in(&lifted, &ops, plain), text_in(&job, &ops, plain));
}

#[test]
fn s15_c11_the_route_and_the_toolpath_ask_the_same_check() {
    // The ATC route's legs go through `route_check`, which calls `crossings`: a known top below
    // the safe Z plus 5 mm is flagged by name, an unknown one says so, a clear one is silent.
    let c: ChangerSetup = changer(2);
    let legs = change_legs(&c, &c.pockets[0], &c.pockets[1]);
    let wall = |top: Option<f64>| {
        Obstacle::boxed(
            "Clamp 3",
            [-115.0, -40.0],
            [-105.0, 0.0],
            0.0,
            top.map(|z| MachineZ::new(z).unwrap()),
        )
    };
    let RouteCheck::Checked(unknown) = route_check(&legs, c.safe_z, Some(&[wall(None)])) else {
        panic!("checked")
    };
    assert_ne!(unknown.len(), 0);
    let RouteCheck::Checked(low) = route_check(&legs, c.safe_z, Some(&[wall(Some(-4.0))])) else {
        panic!("checked")
    };
    assert_eq!(low.len(), unknown.len());
    let RouteCheck::Checked(clear) = route_check(&legs, c.safe_z, Some(&[wall(Some(-30.0))]))
    else {
        panic!("checked")
    };
    assert_eq!(clear.len(), 0);
    // The same leg and keep-out through `crossings` directly say the same.
    let a = MachineXy::new(-100.0, -20.0).unwrap();
    let b = MachineXy::new(-120.0, -20.0).unwrap();
    let leg = PathLeg {
        from: Xyz::new(a.x(), a.y(), c.safe_z.get()).unwrap(),
        to: Xyz::new(b.x(), b.y(), c.safe_z.get()).unwrap(),
        arc: None,
        kind: CrossKind::Rapid,
    };
    let keep = [fixture(
        "Clamp 3",
        [-115.0, -40.0],
        [-105.0, 0.0],
        Top::Known(lvl(-4.0)),
    )];
    assert_eq!(
        crossings(&[leg], &keep, Clearance::for_tool(0.0), Tolerance::DEFAULT).len(),
        1
    );
}
