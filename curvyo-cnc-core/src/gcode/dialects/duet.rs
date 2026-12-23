//! Duet in CNC mode, from the vendor G-code dictionary: `M453` first, `;`
//! comments (`( )` only after `M453`), `G4 P` milliseconds, no `M6`, a pause is `M226`
//! (`M0` stops the job, `M30` deletes a file, so the file just ends), plain drills, no probe
//! (`G38.2` uses the probe's own feed, `G10 L20 P0` is not documented).

use super::Dialect;
use crate::gcode::rules::{
    ArcWords, ChangeStyle, CommentStyle, DrillStyle, DwellUnit, Rules, UNITS,
};

pub(super) const FACTS: Dialect = Dialect {
    key: "duet",
    database_key: None,
    label: "Duet / RRF",
    file_type: "Duet / RRF G-code",
    extension: "g",
    pick_detail: ".g",
    can_send: false,
    manual_change: true,
    hardware: None,
    rules: Rules {
        preamble: &["M453", UNITS],
        change: ChangeStyle::ManualPause {
            stop: "M226",
            probe: false,
        },
        drill: DrillStyle::Plain,
        dwell: DwellUnit::Milliseconds,
        note: Some("The machine must be in CNC mode, else stop the job"),
        comment: CommentStyle::Semicolon,
        end: &[],
        arcs: ArcWords::FlatArcs,
    },
};
