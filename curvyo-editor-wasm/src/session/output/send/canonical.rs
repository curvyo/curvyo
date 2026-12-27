//! Why a canonical job cannot go to the page's connector: the versions it reads, the dialect key of
//! the stored section and the controller's `S` maximum (`specs/bkdk-canonical-machine-interface`
//! S1b-C21, S1b-C23, S1b-C36).

use crate::session::Session;
use crate::session::machines::Mode;

/// The cause of a stored dialect key the controller does not list and this app does not know
/// (S1b-C23); the connector's own refusal of it is the backstop. It also names a Smoothieware or
/// Duet connector that sends no dialect keys (S3j-C14).
pub(super) const NEEDS_NEWER_CONNECTOR: &str = "This machine needs a newer connector";
/// The cause of a laser job on a controller that reports no `S` maximum (S1b-C21).
const NO_S_MAX: &str = "The controller reports no S maximum";
/// The cause of a stored config whose air output has no entry in its outputs.
const NO_AIR_ENTRY: &str = "The connector's config names an air output it does not list";

impl Session {
    /// Why a canonical job that needs version `needs()` cannot go to the page's connector: it
    /// announced canonical versions and not that one (E6 to E8 are canonical 2, S1b-C36). `None`
    /// while the versions are unknown. `needs` is only called when the connector reads less than
    /// this app writes.
    pub(in crate::session) fn canonical_version_cause(
        &self,
        needs: impl FnOnce() -> u32,
    ) -> Option<&'static str> {
        let announced = &self.output.send.canonical;
        if announced.is_empty()
            || announced.contains(&machine_formats_core::gcode::canonical::VERSION)
        {
            return None;
        }
        (!announced.contains(&needs())).then_some(NEEDS_NEWER_CONNECTOR)
    }

    /// Why a canonical job of the machine `id` and `mode` cannot go to the page's connector: the
    /// key its stored section names is not among the keys the controller takes, and for a key
    /// this app does not know either, "This machine needs a newer connector" (S1b-C23). `None`
    /// while the keys are unknown.
    pub(in crate::session) fn canonical_key_cause(
        &self,
        id: &str,
        mode: Mode,
    ) -> Option<&'static str> {
        let key = self.config_section_key(id, mode)?;
        let keys = &self.output.send.keys;
        if keys.is_empty() || keys.contains(&key) {
            return None;
        }
        if self.config_section_known(id, mode) {
            self.send_key_cause(&key)
        } else {
            Some(NEEDS_NEWER_CONNECTOR)
        }
    }

    /// Whether the laser section of machine `id` names a dialect whose `S` scales to the controller's
    /// maximum; a key this app does not know does.
    fn config_scales_to_controller(&self, id: &str) -> bool {
        self.config_section_key(id, Mode::Laser)
            .and_then(|key| machine_formats_core::laser::Dialect::parse(&key))
            .is_none_or(machine_formats_core::laser::Dialect::scales_to_controller)
    }

    /// Why a laser page whose machine is moved cannot send: the controller reports no `S`
    /// maximum (S1b-C21), or its key is not taken (S1b-C23). `None` for a machine that is not
    /// moved, which is sent dialect text as before.
    pub(in crate::session) fn laser_canonical_cause(&self, id: &str) -> Option<&'static str> {
        // One order in every family (ux-notes 2.1): waiting, the S maximum, the key, the copy.
        if let Some(cause) = self.config_wait_cause(id) {
            return Some(cause);
        }
        if !self.config_sends_canonical(id, Mode::Laser) {
            return None;
        }
        // Only a row that scales to the controller's `$30` needs the maximum (S4-C9: Smoothieware's
        // fraction and Marlin's 0 to 255 are the table's own).
        if self.output.send.no_s_max && self.config_scales_to_controller(id) {
            return Some(NO_S_MAX);
        }
        self.canonical_key_cause(id, Mode::Laser)
            .or_else(|| {
                self.canonical_version_cause(|| {
                    self.laser_job().map_or(1, |job| {
                        curvyo_laser_core::job::canonical_version(&job.built.job)
                    })
                })
            })
            .or_else(|| self.laser_config_copy_cause(id))
            .or_else(|| self.config_air_entry_missing(id).then_some(NO_AIR_ENTRY))
    }
}
