//! The serial ports of a change (`specs/0177` MM9, criterion 15): another name for the device a
//! machine drives already is no change of the machine, and what is stored is the name that stays.

use curvyo_connector_core::{ConnectorConfig, ControllerConfig, DeviceKey, MachineId, device_key};

use crate::ports::Devices;

/// The names a change gives, seen by the devices behind them.
pub(super) struct PortNames<'a> {
    devices: &'a Devices,
    /// The new names of devices that stay.
    given: Vec<(MachineId, String)>,
}

fn serial_port(controller: &ControllerConfig) -> Option<String> {
    match device_key(controller)? {
        DeviceKey::Serial(port) => Some(port),
        _ => None,
    }
}

impl<'a> PortNames<'a> {
    pub(super) fn new(devices: &'a Devices) -> Self {
        Self {
            devices,
            given: Vec::new(),
        }
    }

    /// Puts the name the machine `id` of `old` has now into its new `controller` when both name
    /// one device, so the change is judged as the one it is; the new name is kept aside.
    pub(super) fn judge(
        &mut self,
        old: &ConnectorConfig,
        id: MachineId,
        controller: &mut ControllerConfig,
    ) {
        let was = old.machines.iter().find(|m| m.id == Some(id));
        let Some(now) = was.and_then(|m| serial_port(&m.controller)) else {
            return;
        };
        if let Some(port) = controller.serial_port_mut()
            && *port != now
            && self.devices.resolve(port) == self.devices.resolve(&now)
        {
            self.given.push((id, std::mem::replace(port, now)));
        }
    }

    /// `new` as it is to be stored in place of `old`: every port the change gives has its name
    /// that stays, one it leaves alone keeps its own.
    pub(super) fn stored(&self, old: &ConnectorConfig, new: &ConnectorConfig) -> ConnectorConfig {
        let mut stored = new.clone();
        stored.format = old.format;
        for machine in &mut stored.machines {
            let id = machine.id;
            let given = self.given.iter().rfind(|(of, _)| Some(*of) == id);
            let was = old.machines.iter().find(|m| m.id == id);
            let was = was.and_then(|m| serial_port(&m.controller));
            let Some(port) = machine.controller.serial_port_mut() else {
                continue;
            };
            if let Some((_, name)) = given {
                *port = self.devices.stable_name(name);
            } else if was.as_ref() != Some(port) {
                *port = self.devices.stable_name(port);
            }
        }
        stored
    }
}
