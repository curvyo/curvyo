//! The virtual GRBL against `specs/x0k2-continue-job` adrs X3: a controller that changed the tool
//! (`T M6` in grblHAL, a measured length through `G43.1`) reports a work offset with the tool
//! length in it; a reset drops it, so a continue after the reset is refused by the position proof.

use super::tests::ask;
use super::*;
use crate::StopPoint;
use crate::message::{OffsetAxis, OffsetChange};
use crate::millimetres::Millimetres;
use crate::restart::{Now, offset_change, position};

#[test]
fn a_reset_that_dropped_the_tool_length_shows_as_a_changed_work_offset() {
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
        length: None,
    };
    let now = |offset| Now {
        homed: true,
        machine: mm([0.0; 3]),
        offset: mm(offset),
        unbroken: true,
    };
    assert_eq!(position(Some(&stop), &now(stored)), Ok(()));
    assert_eq!(offset_change(Some(&stop), mm(stored)), Some(vec![]));
    g.reset();
    let after = g.modal.coords.offset();
    // The machine is proven; the reset shows as a work offset that is not the one the job ran
    // with, which is the Workpiece step of the flow (criterion 11), not a refusal of the button.
    assert_eq!(position(Some(&stop), &now(after)), Ok(()));
    assert_eq!(
        offset_change(Some(&stop), mm(after)),
        Some(vec![OffsetChange {
            axis: OffsetAxis::Z,
            old: Millimetres(-2.5),
            new: Millimetres(0.0),
        }])
    );
    // Slice 3 (adrs X7, 2026-12-22): an entry that stored the length it ran with counts the
    // dropped length as unchanged, so a same-tool continue shows no Workpiece step.
    let with_length = StopPoint {
        length: Some(crate::ToolLength {
            reference_z: Millimetres(-40.0),
            offset: Millimetres(-2.5),
        }),
        ..stop
    };
    assert_eq!(offset_change(Some(&with_length), mm(after)), Some(vec![]));
    assert_eq!(offset_change(Some(&with_length), mm(stored)), Some(vec![]));
}
