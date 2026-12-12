//! `specs/0161-cnc-output` criteria 13, 15, 19, 44, 79, 80 and 88 and `specs/0159` criterion 87:
//! the CNC and `CutcutGo` goldens pass the connector's line check, the `CutcutGo` goldens and
//! `cnc_grbl_two_parts.nc` run through the real grbl-serial controller on a pseudo-terminal
//! against the virtual GRBL to `Done { Completed }`; without
//! `--spindle` the laser guard still refuses it (`$32=0`); `cnc_grbl_tool_change_probe.nc` holds
//! Paused at each `M0`, resumes twice and completes.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use common::virtual_pty::connected;
use common::{WAIT, line_of, state_of, wait_for, wait_state};
use curvyo_connector_core::virtual_grbl::VirtualGrbl;
use curvyo_connector_core::{JobResult, State};
use curvyo_connector_io::grbl::prepare::prepare;

const GOLDENS: [&str; 21] = [
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_outside.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_inside.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_two_parts.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_profile_on_line.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_pocket.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_drill_peck.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tabs.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_vcarve_rect.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_vcarve_ring.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_material_feeds.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_change.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_change_probe.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_tool_order.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_arcs.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_material_derived.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblm3_two_parts.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblm3_drill_peck.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblm3_tool_change.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblstm_two_parts.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblstm_drill_peck.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grblstm_tool_change.nc"),
];

/// The goldens of `specs/bn46-cnc-flat-and-round-operations` (criteria 13, 22, 30, 39): Face, the
/// Face of a work area, Bore with its helical arcs, Chamfer and Dogbone slot.
const BN46: [&str; 5] = [
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_face.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_face_work_area.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_bore.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_chamfer.nc"),
    include_str!("../../curvyo-cnc-core/tests/fixtures/cnc_grbl_dogbone.nc"),
];

/// The goldens of `GRBL M3` and `GRBL-STM` at the end of [`GOLDENS`]: each twin's two parts, drill
/// and tool change (`specs/t049-cnc-controllers` criterion 4).
const TWINS: std::ops::Range<usize> = 15..21;

/// `bn46` criteria 13, 22, 30, 39: each new golden passes the line check and streams to its end
/// on the virtual GRBL, which runs the Bore's helical arcs as GRBL 1.1 does.
#[test]
fn bn46_goldens_pass_the_line_check_and_complete_on_the_virtual_grbl() {
    for golden in BN46 {
        assert!(prepare(golden).is_ok());
        assert!(golden.lines().all(|l| l.len() <= 79));
        let (end, grbl) = run_job_with(true, golden, None, |c| {
            let deadline = Instant::now() + 20 * WAIT;
            loop {
                let message = c.recv_message(deadline).unwrap();
                if let curvyo_connector_core::Message::Status { state, .. } = message
                    && matches!(state, State::Done { .. })
                {
                    return state;
                }
            }
        });
        assert_eq!(
            end,
            State::Done {
                result: JobResult::Completed
            }
        );
        let g = grbl.lock().unwrap();
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        assert!((g.position()[2] - 5.0).abs() < 1e-3, "{:?}", g.position());
    }
}

#[test]
fn c13_every_golden_line_passes_the_connector_s_line_check() {
    for golden in GOLDENS {
        assert!(prepare(golden).is_ok());
        assert!(golden.lines().all(|l| l.len() <= 79));
    }
}

/// Sends `job` through the connector to the virtual GRBL (its probe plate at machine Z
/// `probe_z`), starts it and lets `run` see it through to its end; the end state and the machine.
fn run_job_with(
    spindle: bool,
    job: &str,
    probe_z: Option<f64>,
    run: impl FnOnce(&mut curvyo_connector_io::client::Connection) -> State,
) -> (State, Arc<Mutex<VirtualGrbl>>) {
    connected(spindle, |c, grbl, _| {
        grbl.lock().unwrap().set_probe_z(probe_z);
        let sent = c.send_job("job.nc", job, Instant::now() + WAIT);
        let end = match sent {
            Err(_) => State::Idle,
            Ok(job) => {
                wait_state(c, State::Ready);
                c.send(&curvyo_connector_core::Message::Start { job_id: job.job_id })
                    .unwrap();
                run(c)
            }
        };
        (end, Arc::clone(grbl))
    })
}

fn run_job(spindle: bool) -> (State, Arc<Mutex<VirtualGrbl>>) {
    run_job_with(spindle, GOLDENS[2], None, |c| {
        let seen = wait_for(c, |s| matches!(state_of(s), State::Done { .. }));
        state_of(&seen)
    })
}

/// `specs/0161-cnc-output` criterion 79: at each `M0` the connector reads Paused with the
/// answered lines before it, so the `M0` is the next line and the comment the one before; Resume
/// goes on, and the job completes after two pauses for the probed change.
#[test]
fn c79_the_probed_change_pauses_twice_at_its_m0_lines_and_completes() {
    let job = GOLDENS[11];
    let lines: Vec<&str> = job.lines().collect();
    let mut comments = Vec::new();
    let (end, grbl) = run_job_with(true, job, Some(12.0), |c| {
        for _ in 0..2 {
            let paused = wait_state(c, State::Paused);
            let answered = usize::try_from(line_of(&paused)).unwrap();
            assert_eq!(lines[answered], "M0", "the M0 is line {}", answered + 1);
            comments.push(lines[answered - 1].to_owned());
            c.send(&curvyo_connector_core::Message::Resume { skip_addons: false })
                .unwrap();
        }
        // The profile's passes at GRBL's default 500 mm/min take longer than `WAIT`.
        let deadline = Instant::now() + 6 * WAIT;
        loop {
            let message = c.recv_message(deadline).unwrap();
            if let curvyo_connector_core::Message::Status { state, .. } = message
                && matches!(state, State::Done { .. })
            {
                return state;
            }
        }
    });
    assert_eq!(
        end,
        State::Done {
            result: JobResult::Completed
        }
    );
    assert_eq!(
        comments,
        [
            "(Tool change: T2 Flat 3.175 mm. Fit the probe clip.)",
            "(Remove the probe clip.)"
        ]
    );
    let g = grbl.lock().unwrap();
    assert!(g.faults.is_empty(), "{:?}", g.faults);
}

#[test]
fn c15_c19_the_two_parts_job_completes_on_the_virtual_grbl_through_the_connector() {
    let (end, grbl) = run_job(true);
    assert_eq!(
        end,
        State::Done {
            result: JobResult::Completed
        }
    );
    let g = grbl.lock().unwrap();
    assert!(g.faults.is_empty(), "{:?}", g.faults);
    assert!(
        g.lines.iter().any(|l| l == "G21G90G17G94"),
        "the job's lines arrived"
    );
    assert!((g.position()[2] - 5.0).abs() < 1e-3, "{:?}", g.position());
}

#[test]
fn without_spindle_mode_the_laser_guard_still_refuses_laser_mode_off() {
    let (end, _) = run_job(false);
    assert_ne!(
        end,
        State::Done {
            result: JobResult::Completed
        }
    );
}

/// The `CutcutGo` goldens of `specs/0159-cutting-plotter` (criteria 86, 87, `adrs.md` PL28), read
/// by path with no crate dependency.
const CUTCUTGO: [&str; 2] = [
    include_str!("../../curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_cut_draw.nc"),
    include_str!("../../curvyo-cutter-core/tests/fixtures/cutter_cutcutgo_perforate.nc"),
];

/// `specs/0159` criterion 87 (b): each `CutcutGo` golden passes the line check and streams through
/// the connector to the virtual GRBL (laser mode off, a machine without a laser) to `Done {
/// Completed }`; `T0` and `T1` pass as GRBL 1.1 takes a T word.
#[test]
fn p87_the_cutcutgo_goldens_complete_on_the_virtual_grbl_through_the_connector() {
    for golden in CUTCUTGO {
        assert!(prepare(golden).is_ok());
        assert!(golden.lines().all(|l| l.len() <= 79));
        let (end, grbl) = run_job_with(true, golden, None, |c| {
            let seen = wait_for(c, |s| matches!(state_of(s), State::Done { .. }));
            state_of(&seen)
        });
        assert_eq!(
            end,
            State::Done {
                result: JobResult::Completed
            }
        );
        let g = grbl.lock().unwrap();
        assert!(g.faults.is_empty(), "{:?}", g.faults);
        assert!(g.lines.iter().any(|l| l == "T1"), "the job's lines arrived");
    }
}

/// `specs/t049-cnc-controllers` criterion 4: a golden of GRBL M3 or GRBL-STM runs to completion
/// on the virtual GRBL like GRBL's; a tool change holds at its `M0` and resumes.
fn twin_completes(index: usize) {
    let golden = GOLDENS[index];
    let pauses = golden.lines().filter(|l| *l == "M0").count();
    let (end, grbl) = run_job_with(true, golden, None, |c| {
        for _ in 0..pauses {
            wait_state(c, State::Paused);
            c.send(&curvyo_connector_core::Message::Resume { skip_addons: false })
                .unwrap();
        }
        let deadline = Instant::now() + 6 * WAIT;
        loop {
            let message = c.recv_message(deadline).unwrap();
            if let curvyo_connector_core::Message::Status { state, .. } = message
                && matches!(state, State::Done { .. })
            {
                return state;
            }
        }
    });
    assert_eq!(
        end,
        State::Done {
            result: JobResult::Completed
        }
    );
    let g = grbl.lock().unwrap();
    assert!(g.faults.is_empty(), "{:?}", g.faults);
}

#[test]
fn t049_c4_grbl_m3_two_parts_completes_on_the_virtual_grbl() {
    twin_completes(TWINS.start);
}

#[test]
fn t049_c4_grbl_m3_tool_change_pauses_once_and_completes_on_the_virtual_grbl() {
    twin_completes(TWINS.start + 2);
}

#[test]
fn t049_c4_grbl_stm_two_parts_completes_on_the_virtual_grbl() {
    twin_completes(TWINS.start + 3);
}

#[test]
fn t049_c4_grbl_stm_tool_change_pauses_once_and_completes_on_the_virtual_grbl() {
    twin_completes(TWINS.start + 5);
}
