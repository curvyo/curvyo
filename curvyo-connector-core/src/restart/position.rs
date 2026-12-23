//! Whether the machine stands where an interrupted job expects it, with the work-offset
//! comparison as a helper (`specs/0132` criterion 12 a, `specs/x0k2-continue-job` adrs X6).

use crate::job_list::StopPoint;
#[cfg(test)]
use crate::job_list::ToolLength;
use crate::message::{OffsetAxis, OffsetChange};
use crate::millimetres::Millimetres;

/// Two work offsets within this distance per axis are the same (mm): the one tolerance of X11.
pub(crate) use crate::turn::SAME;

/// The cause of a position that is not proven: not homed, and no Stop-and-same-place proof.
pub(crate) const NOT_HOMED: &str = "Not homed";

/// What the connector knows of the machine now, for the position proof.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Now {
    /// Homed since the connector identified the controller.
    pub(crate) homed: bool,
    /// The machine position the controller last reported.
    pub(crate) machine: Option<[Millimetres; 3]>,
    /// The work offset the controller last reported.
    pub(crate) offset: Option<[Millimetres; 3]>,
    /// No break of trust since a Stop interrupted the job (Frage 390 C): GRBL kept its count.
    pub(crate) unbroken: bool,
}

/// Rule a of `specs/0132` criterion 12, the machine's half: the position is known, and the
/// machine is homed, or nothing broke since a Stop and the head stands where it stopped. The work
/// offset is not part of it: a changed offset is a step of its own ([`offset_change`]), and a
/// changed machine position is never one (`specs/x0k2-continue-job` criterion 11).
pub(crate) fn position(stop: Option<&StopPoint>, now: &Now) -> Result<(), &'static str> {
    let stored = stop.and_then(|s| s.work_offset);
    let (Some(_), Some(_), Some(_)) = (stored, now.offset, now.machine) else {
        return Err("No position from the machine");
    };
    let same = |a: Option<[Millimetres; 3]>, b: Option<[Millimetres; 3]>| {
        a.zip(b)
            .is_some_and(|(a, b)| a.iter().zip(b).all(|(a, b)| (a.0 - b.0).abs() <= SAME))
    };
    let stood = stop.and_then(|s| s.machine_position);
    if now.homed || (now.unbroken && same(stood, now.machine)) {
        Ok(())
    } else {
        Err(NOT_HOMED)
    }
}

/// The axes whose work offset differs from the stored one by more than [`SAME`], old and new;
/// empty when none does; `None` while the stored or the live offset is unknown. A sensor job's
/// stored Z holds its `G43.1` length: the live Z is the same when it equals the stored Z, or the
/// stored Z less the length (a reset cleared it; adrs X7, 2026-12-22).
pub(crate) fn offset_change(
    stop: Option<&StopPoint>,
    live: Option<[Millimetres; 3]>,
) -> Option<Vec<OffsetChange>> {
    let (stored, live) = (stop?.work_offset?, live?);
    let axes = [OffsetAxis::X, OffsetAxis::Y, OffsetAxis::Z];
    let cleared = stop?.length.map(|l| stored[2].0 - l.offset.0);
    Some(
        axes.into_iter()
            .zip(stored.into_iter().zip(live))
            .filter(|(axis, (old, new))| {
                let dropped =
                    *axis == OffsetAxis::Z && cleared.is_some_and(|z| (z - new.0).abs() <= SAME);
                (old.0 - new.0).abs() > SAME && !dropped
            })
            .map(|(axis, (old, new))| OffsetChange { axis, old, new })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(clippy::unnecessary_wraps)] // the table's cells are options
    fn mm(v: [f64; 3]) -> Option<[Millimetres; 3]> {
        Some(v.map(Millimetres))
    }

    fn stop(offset: Option<[Millimetres; 3]>) -> StopPoint {
        StopPoint {
            machine_position: mm([-100.0, -100.0, 0.0]),
            work_offset: offset,
            run_from: 1,
            exact: true,
            length: None,
        }
    }

    #[test]
    fn position_table() {
        let zero = mm([0.0; 3]);
        let now = |homed, machine, offset| Now {
            homed,
            machine,
            offset,
            unbroken: false,
        };
        let here = mm([-50.0, -50.0, 0.0]);
        let table = [
            (Some(stop(zero)), now(true, here, zero), Ok(())),
            (Some(stop(zero)), now(false, here, zero), Err("Not homed")),
            // A changed offset is no matter of the machine's position (criterion 11).
            (
                Some(stop(zero)),
                now(true, here, mm([5.0, 0.0, 0.0])),
                Ok(()),
            ),
            // The machine cause comes first: a machine that must home says so before the
            // workpiece step can matter.
            (
                Some(stop(zero)),
                now(false, here, mm([5.0, 0.0, 0.0])),
                Err("Not homed"),
            ),
            (
                Some(stop(zero)),
                now(true, None, zero),
                Err("No position from the machine"),
            ),
            (
                Some(stop(zero)),
                now(true, here, None),
                Err("No position from the machine"),
            ),
            (
                Some(stop(None)),
                now(true, here, zero),
                Err("No position from the machine"),
            ),
            (
                None,
                now(true, here, zero),
                Err("No position from the machine"),
            ),
        ];
        for (i, (stop, now, expected)) in table.into_iter().enumerate() {
            assert_eq!(position(stop.as_ref(), &now), expected, "row {i}");
        }
        // Frage 390 C: no break since a Stop and the head where it stopped also prove it.
        let stopped = Now {
            homed: false,
            machine: mm([-100.0, -100.005, 0.0]),
            offset: zero,
            unbroken: true,
        };
        assert_eq!(position(Some(&stop(zero)), &stopped), Ok(()));
        let moved = Now {
            machine: here,
            ..stopped
        };
        assert_eq!(position(Some(&stop(zero)), &moved), Err("Not homed"));
        let broken = Now {
            unbroken: false,
            ..stopped
        };
        assert_eq!(position(Some(&stop(zero)), &broken), Err("Not homed"));
    }

    fn change(axis: OffsetAxis, old: f64, new: f64) -> OffsetChange {
        OffsetChange {
            axis,
            old: Millimetres(old),
            new: Millimetres(new),
        }
    }

    #[test]
    fn offset_change_lists_the_axes_that_differ_old_and_new() {
        let stored = stop(mm([10.0, 5.0, -2.0]));
        let table = [
            (mm([10.0, 5.0, -2.0]), Some(vec![])),
            // Within 0.01 mm per axis nothing changed.
            (mm([10.009, 4.991, -2.01]), Some(vec![])),
            (
                mm([12.5, 5.0, -2.0]),
                Some(vec![change(OffsetAxis::X, 10.0, 12.5)]),
            ),
            (
                mm([10.0, 6.0, -1.5]),
                Some(vec![
                    change(OffsetAxis::Y, 5.0, 6.0),
                    change(OffsetAxis::Z, -2.0, -1.5),
                ]),
            ),
            (None, None),
        ];
        for (i, (live, expected)) in table.into_iter().enumerate() {
            assert_eq!(offset_change(Some(&stored), live), expected, "row {i}");
        }
        // A sensor job's stored Z holds its length; a reset that cleared it is no change.
        let sensor = StopPoint {
            length: Some(ToolLength {
                reference_z: Millimetres(-40.0),
                offset: Millimetres(-2.5),
            }),
            ..stop(mm([10.0, 5.0, -12.0]))
        };
        let sensor_table = [
            (mm([10.0, 5.0, -12.0]), 0),
            (mm([10.0, 5.0, -9.5]), 0),
            (mm([10.0, 5.0, -9.6]), 1),
            (mm([11.0, 5.0, -9.5]), 1),
        ];
        for (i, (live, count)) in sensor_table.into_iter().enumerate() {
            let changes = offset_change(Some(&sensor), live).unwrap();
            assert_eq!(changes.len(), count, "sensor row {i}");
        }
        assert_eq!(offset_change(Some(&stop(None)), mm([0.0; 3])), None);
        assert_eq!(offset_change(None, mm([0.0; 3])), None);
    }
}
