//! The keys of every format of a configuration, turned into the one shape the program holds:
//! formats 1 to 11 have one machine in the top level.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{CONFIG_FORMAT, ConnectorConfig, ConnectorMachine, ControllerConfig, LogLevel, yes};
use crate::addon::AddonConfig;
use crate::input_config::InputConfig;
use crate::settings_lock::LockEntry;
use crate::settings_table::SettingKey;

/// The first format with `[[machines]]`.
const LIST_FORMAT: u32 = 12;

/// The file as it is read, flat keys and list alike; an unknown key is refused.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Shape {
    format: u32,
    name: String,
    #[serde(default)]
    owner: Option<String>,
    #[serde(default)]
    listen: Option<String>,
    #[serde(default)]
    log_level: LogLevel,
    #[serde(default = "yes")]
    advertise: bool,
    #[serde(default)]
    machines: Option<Vec<ConnectorMachine>>,
    // Formats 1 to 11.
    #[serde(default)]
    require_home: Option<bool>,
    #[serde(default)]
    fixed: Option<bool>,
    #[serde(default)]
    controller: Option<ControllerConfig>,
    #[serde(default)]
    addons: Option<Vec<AddonConfig>>,
    #[serde(default)]
    locks: Option<BTreeMap<SettingKey, LockEntry>>,
    #[serde(default)]
    inputs: Option<Vec<InputConfig>>,
}

impl TryFrom<Shape> for ConnectorConfig {
    type Error = String;

    /// The shape follows the format. The machine of an older file is named after the connector
    /// and has no id yet; the format read is kept, so the checks can name it.
    fn try_from(read: Shape) -> Result<Self, String> {
        let format = read.format;
        let flat = [
            ("require_home", read.require_home.is_some()),
            ("fixed", read.fixed.is_some()),
            ("controller", read.controller.is_some()),
            ("addons", read.addons.is_some()),
            ("locks", read.locks.is_some()),
            ("inputs", read.inputs.is_some()),
        ];
        // A newer format keeps either shape, so the check names it instead of a key.
        let newer = format > CONFIG_FORMAT;
        let machines = if format >= LIST_FORMAT && !(newer && read.controller.is_some()) {
            if let Some((key, _)) = flat.iter().find(|(_, present)| *present && !newer) {
                return Err(format!(
                    "`{key}` belongs under [[machines]] in format {format}"
                ));
            }
            read.machines.unwrap_or_default()
        } else {
            if read.machines.is_some() {
                return Err(format!("format {format} has no `machines`"));
            }
            vec![ConnectorMachine {
                id: None,
                name: read.name.clone(),
                require_home: read.require_home.unwrap_or_default(),
                fixed: read.fixed.unwrap_or_default(),
                controller: read.controller.ok_or("missing field `controller`")?,
                addons: read.addons.unwrap_or_default(),
                locks: read.locks.unwrap_or_default(),
                inputs: read.inputs.unwrap_or_default(),
            }]
        };
        Ok(Self {
            format,
            name: read.name,
            owner: read.owner,
            listen: read.listen,
            log_level: read.log_level,
            advertise: read.advertise,
            machines,
        })
    }
}
