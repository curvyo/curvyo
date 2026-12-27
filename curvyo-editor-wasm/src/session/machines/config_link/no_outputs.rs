//! Whether the dialect of a section takes neither an output word nor an add-on marker, in the connector's
//! own words ("`LinuxCNC` takes no outputs yet", `ux-notes.md` 7.2 and 11.5 cause 1).

use curvyo_connector_core::canonical::{family_of_key, row};
use machine_formats_core::laser::{Dialect, Lack, Need, lacks};

use super::section::Mode;

/// "<Name> takes no outputs yet" for the dialect `key` of a section of `mode` when its controller
/// takes none (`LinuxCNC`, Smoothieware, the Duet, Marlin), `None` where it takes outputs or the key
/// is unknown. The mill answers by the connector's own family table, the laser by the dialect row.
pub(in crate::session) fn takes_no_outputs(mode: Mode, key: &str) -> Option<String> {
    let name = match mode {
        Mode::Spindle => {
            let row = row(family_of_key(key)?);
            (!row.outputs).then_some(row.name)?
        }
        Mode::Laser => {
            let dialect = Dialect::parse(key)?;
            let need = Need {
                outputs: true,
                ..Need::default()
            };
            lacks(dialect, need)
                .contains(&Lack::Outputs)
                .then(|| dialect.name())?
        }
    };
    Some(format!("{name} takes no outputs yet"))
}
