//! Which machine of a connector has which device open, so that two links never share one that the
//! configuration could not tell apart (`specs/0177` MM9, criterion 15).

use std::sync::{Arc, Mutex};

use curvyo_connector_core::{DeviceKey, MachineId};

use crate::connector::common::locked;

/// The devices in use.
#[derive(Debug, Default)]
pub(crate) struct Claims(Mutex<Vec<(MachineId, DeviceKey)>>);

/// A device in use by one machine until this value is dropped, however its link ends.
#[derive(Debug)]
pub(crate) struct Claim {
    claims: Arc<Claims>,
    entry: (MachineId, DeviceKey),
}

impl Claims {
    /// `device` for `machine`.
    ///
    /// # Errors
    /// The other machine that has it.
    pub(crate) fn claim(
        self: &Arc<Self>,
        machine: MachineId,
        device: DeviceKey,
    ) -> Result<Claim, MachineId> {
        let mut held = locked(&self.0);
        if let Some((by, _)) = held
            .iter()
            .find(|(by, key)| *by != machine && key.clashes(&device))
        {
            return Err(*by);
        }
        let entry = (machine, device);
        held.push(entry.clone());
        Ok(Claim {
            claims: Arc::clone(self),
            entry,
        })
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        let mut held = locked(&self.claims.0);
        if let Some(at) = held.iter().position(|entry| *entry == self.entry) {
            held.remove(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_free_again_when_its_link_is_gone() {
        let claims = Arc::new(Claims::default());
        let [a, b] = [1, 2].map(|n| MachineId::new(uuid::Uuid::from_u128(n)));
        let port = DeviceKey::Serial("/dev/ttyUSB0".to_owned());
        let held = claims.claim(a, port.clone()).unwrap();
        assert_eq!(claims.claim(b, port.clone()).unwrap_err(), a);
        assert!(claims.claim(b, DeviceKey::net("mill", 23)).is_ok());
        drop(held);
        assert!(claims.claim(b, port).is_ok());
    }
}
