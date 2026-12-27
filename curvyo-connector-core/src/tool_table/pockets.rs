//! The pocket rules of a tool number in the machine config's changer
//! (`specs/cac8` criterion 25, ADR nht4 decision 6, note MS23).

use machine_formats_core::gcode::MachineConfig;

use super::TableRefusal;

/// The tool number of each pocket of the config's changer, in list order; empty without a changer.
#[must_use]
pub fn pocket_numbers(config: &MachineConfig) -> Vec<u32> {
    config
        .spindle
        .as_ref()
        .and_then(|s| s.changer.as_ref())
        .map(|c| c.pockets.iter().map(|p| p.tool).collect())
        .unwrap_or_default()
}

/// The list position of the first of `pockets` (as [`pocket_numbers`] lists them) that holds `number`.
#[must_use]
pub fn position_in(pockets: &[u32], number: u32) -> Option<usize> {
    pockets.iter().position(|t| *t == number)
}

/// The list position of the first pocket that holds `number`, the one the plan takes; `None` when the
/// config has no changer or no pocket holds it.
#[must_use]
pub fn pocket_of(config: &MachineConfig, number: u32) -> Option<usize> {
    position_in(&pocket_numbers(config), number)
}

/// Picks pocket `pocket` for `number`: the pocket takes the number, and if the number had a pocket, that
/// pocket takes the picked one's old number, so no number is doubled. Where the number had no pocket,
/// the picked pocket's old number is replaced; a caller that must not lose a row's number refuses a
/// pocket another row holds first. Positions stay.
///
/// # Errors
/// [`TableRefusal`] when the config has no changer or the pocket is not in it.
pub fn pick(config: &mut MachineConfig, number: u32, pocket: usize) -> Result<(), TableRefusal> {
    let before = pocket_of(config, number);
    let Some(changer) = config.spindle.as_mut().and_then(|s| s.changer.as_mut()) else {
        return Err(TableRefusal(
            "spindle.changer: the config has no changer".to_owned(),
        ));
    };
    let count = changer.pockets.len();
    let Some(picked) = changer.pockets.get_mut(pocket) else {
        return Err(TableRefusal(format!(
            "spindle.changer.pockets.{pocket}: the changer has {count} pockets"
        )));
    };
    let old = picked.tool;
    picked.tool = number;
    if let Some(q) = before.filter(|q| *q != pocket) {
        changer.pockets[q].tool = old;
    }
    Ok(())
}
