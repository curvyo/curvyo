//! Asking the cloud to delete this device group's own room (`specs/yccg-cloud` criterion 133 e):
//! only the browser that lost the founding race does it, for the empty group it just made.

use curvyo_sync_core::SessionError;

use super::DeviceGroupGlue;

impl DeviceGroupGlue {
    /// Asks the server to delete the group's room. The answer is [`deleted`](Self::deleted),
    /// which the deletion this session asked for sets as any other; nothing local is touched.
    ///
    /// # Errors
    /// `NotAdmin`, `NotAMember`, `Offline` and `Ended`, as
    /// [`curvyo_sync_core::ClientSession::delete_room`]; nothing was sent then.
    pub fn delete_room(&mut self) -> Result<(), SessionError> {
        self.client.delete_room()?;
        self.pump();
        Ok(())
    }
}
