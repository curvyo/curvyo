//! What Send asks of the config link (`specs/bkdk-canonical-machine-interface` S1b-C20,
//! S1b-C23): whether the connector holds the section of a job's mode, so the job goes as
//! canonical text, and which dialect key that section names.

use super::super::super::Session;
use curvyo_cnc_core::CncValues;

use super::section::{Held, Mode, Values};

impl Session {
    /// Whether a job of `mode` of machine `id` goes as canonical text: the connector holds the
    /// section of that mode, whether or not the block of S1b-C19 stands, because the connector
    /// translates with what it holds **(Proposal)**. A connector that predates the config, or
    /// holds no section for the mode, is sent dialect text from the copy as before.
    pub(in crate::session) fn config_sends_canonical(&self, id: &str, mode: Mode) -> bool {
        self.config_links.links.get(id).is_some_and(|link| {
            !link.unsupported
                && link
                    .raw
                    .as_ref()
                    .and_then(|raw| raw.get(mode.key()))
                    .is_some_and(|section| !section.is_null())
        })
    }

    /// How the config the connector holds for laser machine `id` carries the air pump's flow
    /// (S2-C8); `None` while it holds no readable laser section.
    pub(in crate::session) fn config_air_word(
        &self,
        id: &str,
    ) -> Option<machine_formats_core::laser::AirWord> {
        match self.config_held(id, Mode::Laser)? {
            Held::Config(config) => curvyo_laser_core::air_word(&config),
            _ => None,
        }
    }

    /// Whether the config the connector holds for laser machine `id` names an air output it has no
    /// entry for: it cannot carry a job, Send refuses it (no fallback to another word).
    pub(in crate::session) fn config_air_entry_missing(&self, id: &str) -> bool {
        matches!(
            self.config_held(id, Mode::Laser),
            Some(Held::Config(config)) if curvyo_laser_core::air_word(&config).is_none()
        )
    }

    /// The dialect key the connector's section of `mode` names, as the connector wrote it.
    pub(in crate::session) fn config_section_key(&self, id: &str, mode: Mode) -> Option<String> {
        self.config_links
            .links
            .get(id)?
            .raw
            .as_ref()?
            .get(mode.key())?
            .get("dialect")?
            .as_str()
            .map(str::to_owned)
    }

    /// Whether this app reads the connector's section of `mode` (a key or field it does not know
    /// makes it unreadable).
    pub(in crate::session) fn config_section_known(&self, id: &str, mode: Mode) -> bool {
        matches!(self.config_held(id, mode), Some(Held::Config(_)))
    }

    /// Whether the values of a page's copy say what the connector's section of machine `id` says,
    /// so the dialect text of the copy is the text the connector streams (S1b-C22 B). While the
    /// block of S1b-C19 stands, or after Keep until the page is updated (UX 2.10), the two differ
    /// and the connector writes its own.
    fn config_holds_copy(&self, id: &str, copy: &Values) -> bool {
        matches!(
            self.config_held(id, copy.mode()),
            Some(Held::Config(config)) if copy.with(&config) == *copy
        )
    }

    /// [`Self::config_holds_copy`] for a CNC page's copy.
    pub(in crate::session) fn config_holds_cnc_copy(&self, id: &str, copy: &CncValues) -> bool {
        self.config_holds_copy(id, &Values::Cnc(Box::new(copy.clone())))
    }

    /// Whether the connector's answer for machine `id` has been taken (a link stands).
    pub(in crate::session) fn config_linked(&self, id: &str) -> bool {
        self.config_links.links.contains_key(id)
    }

    /// Why Send of machine `id` waits for the connector (the architect's question on a differing
    /// copy, default A): the connector announced canonical keys but this app has not taken its
    /// answer yet, or a write of the config is on its way. The first of the setup causes (ux-notes
    /// 2.1), after the causes of slice 1 (kind, dialect keys; ux-notes 1.3): the causes after it
    /// are read from a config that is not final yet.
    pub(in crate::session) fn config_wait_cause(&self, id: &str) -> Option<&'static str> {
        if !self.config_links.links.contains_key(id) {
            return self.send_keys_announced().then_some(CONFIG_PENDING);
        }
        (self.config_write_in_flight(id) || self.config_links.queued.iter().any(|q| q.id == id))
            .then_some(CONFIG_SAVING)
    }

    /// Why Send of machine `id` waits on the page's copy: the block of S1b-C19 stands, so the owner
    /// presses Keep first; or the copy differs from the section the connector drives (after Keep
    /// or a push until Update pages), so the checks and the text would be the copy's and the
    /// machine's would not. The last of the Send causes, in every family (ux-notes 2.1).
    fn config_copy_cause(&self, id: &str, copy: &Values) -> Option<&'static str> {
        let link = self.config_links.links.get(id)?;
        if link.unsupported {
            return None;
        }
        let held = self.config_held(id, copy.mode())?;
        if !matches!(held, Held::Config(_)) || self.config_holds_copy(id, copy) {
            return None;
        }
        Some(if self.config_block_stands(id) {
            CONFIG_KEEP_FIRST
        } else {
            CONFIG_DIFFERS
        })
    }

    /// [`Self::config_copy_cause`] for a CNC page's copy.
    pub(in crate::session) fn cnc_config_copy_cause(
        &self,
        id: &str,
        copy: &CncValues,
    ) -> Option<&'static str> {
        self.config_copy_cause(id, &Values::Cnc(Box::new(copy.clone())))
    }

    /// [`Self::config_copy_cause`] for the laser page that is active.
    pub(in crate::session) fn laser_config_copy_cause(&self, id: &str) -> Option<&'static str> {
        let copy = self.active_copy()?.read.copy.values;
        self.config_copy_cause(id, &Values::Laser(Box::new(copy)))
    }
}

/// The cause while the connector's answer to `GetMachineConfig` has not been taken.
const CONFIG_PENDING: &str = "Reading the connector's setup";
/// The cause while a write of the config is on its way.
const CONFIG_SAVING: &str = "Saving the connector's setup";
/// The cause while the block of S1b-C19 stands: the owner's first step is Keep (UX 2.3).
const CONFIG_KEEP_FIRST: &str = "Keep the connector's setup first";
/// The cause while the page's copy differs from the connector's setup and Keep is done.
const CONFIG_DIFFERS: &str = "Update this page to the connector's setup";
