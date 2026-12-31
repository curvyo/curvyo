//! The virtual GRBL against `specs/bn46-cnc-flat-and-round-operations` criterion 22: a helical
//! arc (`G2` or `G3` with a Z word) runs as GRBL 1.1's `mc_arc` does, the linear axis moved
//! evenly over the chords, and its planner time is the chords' time.

use super::tests::text;
use super::*;

fn run(lines: &str) -> VirtualGrbl {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    g.receive(lines.as_bytes());
    let mut out = String::new();
    for _ in 0..20_000 {
        out += &text(&g.advance(0.05));
        if !g.moving() && out.matches("ok").count() >= lines.lines().count() {
            break;
        }
    }
    assert!(!out.contains("error"), "{out}");
    g
}

#[test]
fn c22_a_helical_arc_runs_its_turns_on_the_circle_and_drops_evenly() {
    // Two half turns of a helix of radius 7 about (50, 50): down 0.75 mm each.
    let g = run("G0 X57 Y50\nG1 Z0 F800\nG2 X43 Y50 I-7 J0 Z-0.75 F800\nG2 X57 Y50 I7 J0 Z-1.5\n");
    let helix: Vec<[f64; 3]> = g.executed.iter().skip(2).map(|e| e.target).collect();
    assert!(helix.len() > 100, "{} chords", helix.len());
    let mut z = 0.0;
    for p in &helix {
        let r = libm::hypot(p[0] - 50.0, p[1] - 50.0);
        assert!((r - 7.0).abs() < 1e-4, "{p:?}");
        assert!(p[2] <= z + 1e-9 && p[2] >= -1.5 - 1e-9, "{p:?}");
        z = p[2];
    }
    let end = g.position();
    assert!(
        (end[0] - 57.0).abs() < 1e-3 && (end[1] - 50.0).abs() < 1e-3 && (end[2] + 1.5).abs() < 1e-3
    );
    // Halfway the first half turn it is a quarter down: Z -0.375 at the top of the circle.
    let top = helix
        .iter()
        .take_while(|p| p[0] > 43.0 + 1e-6)
        .min_by(|a, b| (a[0] - 50.0).abs().total_cmp(&(b[0] - 50.0).abs()))
        .unwrap();
    assert!((top[2] + 0.375).abs() < 0.02, "{top:?}");
}

#[test]
fn c22_the_planner_times_a_helical_arc_as_its_chords() {
    let s = GrblSettings::default();
    let arc = plan_time("G1 X57 F600\nG2 X43 Y0 I-7 J0 Z-1\n", &s);
    let chords = arc_segments(
        [57.0, 0.0, 0.0],
        [43.0, 0.0, -1.0],
        [-7.0, 0.0],
        7.0,
        true,
        0.002,
    )
    .iter()
    .fold(String::new(), |mut out, p| {
        let _ = std::fmt::Write::write_fmt(
            &mut out,
            format_args!("X{:.6} Y{:.6} Z{:.6}\n", p[0], p[1], p[2]),
        );
        out
    });
    let flat = plan_time(&format!("G1 X57 F600\n{chords}"), &s);
    assert!((arc.total.get() - flat.total.get()).abs() / flat.total.get() < 0.01);
}
