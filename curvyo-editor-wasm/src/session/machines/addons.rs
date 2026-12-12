//! The add-ons of a laser machine as the Machines tab shows them and edits them
//! (`specs/qg91-machine-heads` criteria 34, 35; `ux-notes.md` 14.1, 14.2): the Air pump block,
//! the typed text of its fields and the History name of each edit.

use curvyo_laser_core::{
    Addon, AddonError, Drive, HookAddonId, add_air_pump, air_pump, air_pump_mut,
};
use serde::Serialize;

/// The Air pump block; every number as the field shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AirPumpView {
    /// `controller` or `hook`.
    pub drive: &'static str,
    /// The Default flow in whole percent.
    pub default_flow: String,
    /// The analog output number.
    pub output: String,
    /// The connector add-on id, empty for none.
    pub hook: String,
}

/// The Add-ons section of a maker's laser machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddonsView {
    /// The Air pump, `None` while the machine has none (the Add-on control shows).
    pub air_pump: Option<AirPumpView>,
}

/// The Add-ons section of a machine with `addons`.
pub(super) fn addons_view(addons: &[Addon]) -> AddonsView {
    AddonsView {
        air_pump: air_pump(addons).map(|pump| AirPumpView {
            drive: pump.drive.as_str(),
            default_flow: pump.default_flow.get().to_string(),
            output: pump.output.get().to_string(),
            hook: pump
                .hook
                .as_ref()
                .map_or_else(String::new, |id| id.as_str().to_owned()),
        }),
    }
}

/// A typed whole number, refused with `refusal` when it is none.
fn typed(text: &str, refusal: AddonError) -> Result<f64, AddonError> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or(refusal)
}

/// The add-ons `addons` with the edit `key` applied: `addon_add` adds the Air pump with the hook
/// id `text` (empty for none), `addon.delete` removes it, and `addon.drive`, `.flow`, `.output`,
/// `.hook` set it from `text`. `None` for a key of another field.
pub(super) fn edit_addons(
    addons: &mut Vec<Addon>,
    key: &str,
    text: &str,
) -> Option<Result<(), String>> {
    if key == "addon_add" {
        return Some(add_air_pump(addons, HookAddonId::parse(text)).map_err(|e| e.to_string()));
    }
    let field = key.strip_prefix("addon.")?;
    if field == "delete" {
        addons.clear();
        return Some(Ok(()));
    }
    let Some(pump) = air_pump_mut(addons) else {
        return Some(Err(String::new()));
    };
    let edit = match field {
        "drive" => match Drive::parse(text) {
            Some(drive) => {
                pump.drive = drive;
                Ok(())
            }
            None => return Some(Err(String::new())),
        },
        "flow" => typed(text, AddonError::Flow).and_then(|n| pump.set_default_flow(n)),
        "output" => typed(text, AddonError::Output).and_then(|n| pump.set_output(n)),
        "hook" => match HookAddonId::parse(text) {
            Some(id) => {
                pump.hook = Some(id);
                Ok(())
            }
            None => return Some(Err(String::new())),
        },
        _ => return Some(Err(String::new())),
    };
    Some(edit.map_err(|e| e.to_string()))
}

/// The History name of the add-on edit `key`: "Add air pump", "Delete air pump", else "Edit air
/// pump" (ux-notes 14.2); `None` for a key that is no add-on edit.
pub(super) fn step_name(key: &str) -> Option<&'static str> {
    if key == "addon_add" {
        return Some("Add air pump");
    }
    Some(match key.strip_prefix("addon.")? {
        "delete" => "Delete air pump",
        _ => "Edit air pump",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_edit_the_air_pump_and_name_their_steps() {
        let mut addons = Vec::new();
        edit_addons(&mut addons, "addon_add", "air")
            .unwrap()
            .unwrap();
        let view = addons_view(&addons).air_pump.unwrap();
        assert_eq!(
            (view.drive, view.default_flow.as_str(), view.hook.as_str()),
            ("hook", "100", "air")
        );
        assert_eq!(
            edit_addons(&mut addons, "addon.flow", "101").unwrap(),
            Err("Default flow is 0 to 100 %.".to_owned())
        );
        edit_addons(&mut addons, "addon.drive", "controller")
            .unwrap()
            .unwrap();
        edit_addons(&mut addons, "addon.output", "3")
            .unwrap()
            .unwrap();
        let view = addons_view(&addons).air_pump.unwrap();
        assert_eq!(
            (view.drive, view.output.as_str(), view.hook.as_str()),
            ("controller", "3", "air")
        );
        assert_eq!(step_name("addon_add"), Some("Add air pump"));
        assert_eq!(step_name("addon.flow"), Some("Edit air pump"));
        assert_eq!(step_name("addon.delete"), Some("Delete air pump"));
        assert_eq!(step_name("head.0.name"), None);
        edit_addons(&mut addons, "addon.delete", "")
            .unwrap()
            .unwrap();
        assert_eq!(addons_view(&addons).air_pump, None);
    }
}
