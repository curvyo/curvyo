//! The virtual GRBL against `specs/x0k2-continue-job` adrs X3: a controller that changed the tool
//! (`T M6` in grblHAL, a measured length through `G43.1`) reports a work offset with the tool
//! length in it; a reset drops it, so a continue after the reset is refused by the position proof.

use super::tests::ask;
use super::*;
use crate::StopPoint;
use crate::millimetres::Millimetres;
use crate::restart::{Now, position};

#[test]
fn a_continue_after_a_reset_that_dropped_the_tool_length_is_refused_by_the_work_offset() {
    let mut g = VirtualGrbl::new(GrblSettings::default());
    g.take_output();
    ask(&mut g, "G21 G90");
    ask(&mut g, "G43.1 Z-2.5");
    let mm = |v: [f64; 3]| Some(v.map(Millimetres));
    let stored = g.modal.coords.offset();
    assert!(
        (stored[2] + 2.5).abs() < 1e-9,
        "the tool length is in the offset"
    );
    let stop = StopPoint {
        machine_position: mm([0.0; 3]),
        work_offset: mm(stored),
        run_from: 1,
        exact: true,
    };
    let now = |offset| Now {
        homed: true,
        machine: mm([0.0; 3]),
        offset: mm(offset),
        unbroken: true,
    };
    assert_eq!(position(Some(&stop), &now(stored)), Ok(()));
    g.reset();
    let after = g.modal.coords.offset();
    assert_eq!(
        position(Some(&stop), &now(after)),
        Err("Work offset changed")
    );
}
