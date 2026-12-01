//! The virtual GRBL against `specs/0161-cnc-output` criterion 78: `M0`, the probe `G38.2` to
//! `G38.5` and the offsets `G10`, `G28`, `G30`, `G53`, `G92` and `G43.1`.

use std::collections::VecDeque;

use super::tests::{ask, router, text};
use super::*;

fn grbl() -> VirtualGrbl {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    g
}

fn status(g: &mut VirtualGrbl) -> String {
    g.receive(b"?");
    text(&g.take_output())
}

/// Lets the machine run until nothing moves; what it printed.
fn settle(g: &mut VirtualGrbl) -> String {
    let mut out = String::new();
    for _ in 0..10_000 {
        out += &text(&g.advance(0.05));
        if !g.moving() {
            break;
        }
    }
    out + &text(&g.advance(0.05))
}

fn at(g: &VirtualGrbl, want: [f64; 3]) {
    let p = g.position();
    for axis in 0..3 {
        assert!((p[axis] - want[axis]).abs() < 1e-3, "{p:?} vs {want:?}");
    }
}

#[test]
fn c78_m0_finishes_the_queued_moves_holds_and_answers_after_the_resume() {
    let mut g = grbl();
    g.receive(b"G1 X5 F500\nM0\nG0 X0\n");
    let out = settle(&mut g);
    assert_eq!(out, "ok\r\n", "only the G1 is answered");
    for _ in 0..50 {
        assert_eq!(text(&g.advance(0.1)), "");
    }
    assert!(status(&mut g).starts_with("<Hold:0|MPos:5.000,0.000,0.000"));
    // The connector's spindle stop toggle in a hold is real-time: it never enters the buffer.
    g.receive(&[0x9E]);
    g.receive(b"~");
    let out = settle(&mut g);
    assert_eq!(out, "ok\r\nok\r\n", "the M0, then the G0");
    assert!(g.faults.is_empty(), "{:?}", g.faults);
    at(&g, [0.0; 3]);
    assert!(status(&mut g).starts_with("<Idle|"));
}

#[test]
fn c78_g38_2_stops_at_the_plate_and_g10_l20_puts_the_work_zero_below_it() {
    let mut g = grbl();
    g.set_probe_z(Some(-12.0));
    assert_eq!(ask(&mut g, "G0 Z-2"), "ok\r\n");
    settle(&mut g);
    let out = ask(&mut g, "G91 G38.2 Z-25 F50");
    assert_eq!(out, "[PRB:0.000,0.000,-12.000:1]\r\nok\r\n");
    at(&g, [0.0, 0.0, -12.0]);
    assert_eq!(ask(&mut g, "G90"), "ok\r\n");
    assert_eq!(ask(&mut g, "G10 L20 P0 Z10"), "ok\r\n");
    assert_eq!(ask(&mut g, "$10=0"), "ok\r\n");
    assert!(status(&mut g).starts_with("<Idle|WPos:0.000,0.000,10.000"));
    ask(&mut g, "G0 Z0");
    settle(&mut g);
    at(&g, [0.0, 0.0, -22.0]);
}

#[test]
fn c78_probe_alarms_4_and_5_and_the_no_error_forms() {
    // G38.2 and G38.4 raise alarm 5 when nothing changes within the move.
    let mut g = grbl();
    assert!(ask(&mut g, "G38.2 Z-5 F50").starts_with("ALARM:5\r\n"));
    let mut g = grbl();
    g.set_probe_z(Some(-1.0));
    ask(&mut g, "G0 Z-3");
    settle(&mut g);
    assert!(ask(&mut g, "G38.4 Z-5 F50").starts_with("ALARM:5\r\n"));
    // G38.3 and G38.5 end without an alarm.
    let mut g = grbl();
    assert_eq!(
        ask(&mut g, "G38.3 Z-5 F50"),
        "[PRB:0.000,0.000,-5.000:0]\r\nok\r\n"
    );
    let mut g = grbl();
    g.set_probe_z(Some(-1.0));
    ask(&mut g, "G0 Z-3");
    settle(&mut g);
    assert_eq!(
        ask(&mut g, "G38.5 Z0 F50"),
        "[PRB:0.000,0.000,-1.000:1]\r\nok\r\n"
    );
    // Alarm 4: the probe already in the state it seeks.
    let mut g = grbl();
    g.set_probe_z(Some(1.0));
    assert!(ask(&mut g, "G38.2 Z-5 F50").starts_with("ALARM:4\r\n"));
    let mut g = grbl();
    assert!(ask(&mut g, "G38.4 Z-5 F50").starts_with("ALARM:4\r\n"));
    assert!(g.alarmed());
}

#[test]
fn c78_offsets_act_as_grbl_1_1_does() {
    let mut g = grbl();
    // G10 L2: system 1 (G54) at X10 Y20.
    for line in ["G10 L2 P1 X10 Y20", "G0 X0 Y0"] {
        assert_eq!(ask(&mut g, line), "ok\r\n", "{line}");
    }
    settle(&mut g);
    at(&g, [10.0, 20.0, 0.0]);
    // G92: the position reads X5; G92.1 clears it.
    ask(&mut g, "G92 X5");
    ask(&mut g, "G0 X0");
    settle(&mut g);
    at(&g, [5.0, 20.0, 0.0]);
    ask(&mut g, "G92.1");
    ask(&mut g, "G0 X0");
    settle(&mut g);
    at(&g, [10.0, 20.0, 0.0]);
    // G43.1: the tool length offset; G49 clears it.
    ask(&mut g, "G43.1 Z2");
    ask(&mut g, "G0 Z0");
    settle(&mut g);
    at(&g, [10.0, 20.0, 2.0]);
    ask(&mut g, "G49");
    ask(&mut g, "G0 Z0");
    settle(&mut g);
    at(&g, [10.0, 20.0, 0.0]);
    // G53: machine coordinates for its block only.
    ask(&mut g, "G53 G0 X1 Y1");
    settle(&mut g);
    at(&g, [1.0, 1.0, 0.0]);
    // G28.1 stores, G28 returns; G30 through its intermediate point.
    ask(&mut g, "G28.1");
    ask(&mut g, "G0 X50");
    settle(&mut g);
    ask(&mut g, "G28");
    settle(&mut g);
    at(&g, [1.0, 1.0, 0.0]);
    ask(&mut g, "G53 G0 X3 Y4");
    settle(&mut g);
    ask(&mut g, "G30.1");
    ask(&mut g, "G0 X50");
    settle(&mut g);
    let before = g.executed.len();
    ask(&mut g, "G30 Z5");
    settle(&mut g);
    assert_eq!(g.executed[before].target, [60.0, 4.0, 5.0], "intermediate");
    at(&g, [3.0, 4.0, 0.0]);
    // G55 picks system 2.
    ask(&mut g, "G10 L2 P2 X100");
    ask(&mut g, "G55 G0 X0");
    settle(&mut g);
    at(&g, [100.0, 4.0, 0.0]);
}

#[test]
fn c78_c16_offset_and_probe_refusals_have_grbl_1_1_s_numbers() {
    let table = [
        ("G10 L2 X1", "error:28"),
        ("G10 L2 P7 X1", "error:29"),
        ("G10 L3 P1 X1", "error:20"),
        ("G10 L2 P1", "error:26"),
        ("G92", "error:26"),
        ("G43.1 X1", "error:37"),
        ("G0 G28 X1", "error:24"),
        ("G38.2 F50", "error:26"),
        ("G38.2 Z0 F50", "error:33"),
        ("G38.2 Z-1", "error:22"),
        ("G53 G2 X1", "error:30"),
        ("G59.1", "error:23"),
        ("G38.1 Z-1 F50", "error:20"),
    ];
    for (line, want) in table {
        let mut g = grbl();
        assert_eq!(ask(&mut g, line), format!("{want}\r\n"), "{line}");
    }
}

#[test]
fn c78_the_planner_counts_a_probe_to_its_end_and_a_pause_as_nothing() {
    let s = GrblSettings::default();
    let with = plan_time("G1 Z-5 F300\nM0\nG91 G38.2 Z-5 F300\nG90\n", &s);
    let without = plan_time("G1 Z-5 F300\nG4 P0\nG91 G1 Z-5\nG90\n", &s);
    assert!((with.total.get() - without.total.get()).abs() < 1e-9);
    assert!(with.total.get() > 0.0);
}

/// The slice 6 goldens (`specs/0161` criterion 80) and the pauses each makes.
const SLICE_6: [(&str, usize); 3] = [
    (
        include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_change.nc"),
        1,
    ),
    (
        include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_change_probe.nc"),
        2,
    ),
    (
        include_str!("../../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_order.nc"),
        1,
    ),
];

/// Streams `job` with character counting as the connector does, resuming with `~` at each
/// `M0`; the replies, how many pauses were resumed and the probe contacts' machine Z.
fn stream_resuming(g: &mut VirtualGrbl, job: &str) -> (Vec<String>, usize, Vec<f64>) {
    let lines: Vec<String> = job.lines().map(crate::gcode_line::strip).collect();
    let mut in_flight: VecDeque<usize> = VecDeque::new();
    let (mut next, mut resumed) = (0, 0);
    let (mut replies, mut contacts) = (Vec::new(), Vec::new());
    let mut pending = String::new();
    for _ in 0..10_000_000 {
        while next < lines.len() && in_flight.iter().sum::<usize>() + lines[next].len() < RX_SIZE {
            g.receive(format!("{}\n", lines[next]).as_bytes());
            in_flight.push_back(lines[next].len() + 1);
            next += 1;
        }
        pending += &text(&g.advance(0.005));
        while let Some(at) = pending.find("\r\n") {
            let line: String = pending.drain(..at + 2).collect();
            let line = line.trim_end().to_owned();
            if let Some(prb) = line.strip_prefix("[PRB:") {
                let z = prb.split([',', ':']).nth(2).unwrap();
                contacts.push(z.parse::<f64>().unwrap());
            }
            if line == "ok" || line.starts_with("error:") || line.starts_with("ALARM:") {
                in_flight.pop_front();
                replies.push(line);
            }
        }
        if g.paused {
            resumed += 1;
            g.receive(b"~");
        }
        if next == lines.len() && in_flight.is_empty() && !g.moving() {
            break;
        }
    }
    (replies, resumed, contacts)
}

/// `specs/0161-cnc-output` criterion 80: each slice 6 golden runs on the virtual GRBL, resumed
/// at each `M0`, the plate's top 2 mm above where the first tool's zero put it, to its last move
/// without an error; after the probe the work Z zero lies the plate thickness below the contact.
#[test]
fn c80_each_slice_6_golden_runs_to_its_last_move_resumed_at_each_pause() {
    for (job, pauses) in SLICE_6 {
        let mut g = VirtualGrbl::new(router());
        g.take_output();
        g.set_probe_z(Some(12.0));
        let (replies, resumed, contacts) = stream_resuming(&mut g, job);
        assert!(replies.iter().all(|r| r == "ok"), "{replies:?}");
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        assert_eq!(resumed, pauses);
        let end = g.coords().to_work(g.position());
        let want = super::tests::last_position(job);
        for axis in 0..3 {
            assert!((end[axis] - want[axis]).abs() < 1e-3, "{end:?} {want:?}");
        }
        if pauses == 2 {
            assert_eq!(contacts.len(), 1);
            let zero = g.coords().offset()[2];
            assert!(
                (contacts[0] - zero - 10.0).abs() < 1e-3,
                "{contacts:?} {zero}"
            );
        } else {
            assert_eq!(contacts.len(), 0);
        }
    }
}
