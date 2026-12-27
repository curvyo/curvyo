//! The pocket of a tool row: one `SetMachineConfig` on the config's `base`, shown from its changer
//! (`specs/cac8` criterion 25, MS23).

use curvyo_connector_core::tool_table::pockets;
use serde_json::Value;

use super::super::tool_table::Source;
use super::section::{Held, Mode};
use super::{Outgoing, Write, WriteState};
use crate::session::Session;

impl Session {
    /// The tool number of each pocket of machine `id`'s changer, in pocket order: from the connector's
    /// config while a link of a connector that knows configs stands, else from the record's copy
    /// (bkdk 2.5). `None` where there is no changer, or a connected connector holds no spindle
    /// section (no pocket is shown and none can be picked).
    pub(in crate::session) fn config_pockets(&self, id: &str) -> Option<Vec<u32>> {
        let config = match self.config_links.links.get(id) {
            Some(link) if !link.unsupported => match self.config_held(id, Mode::Spindle)? {
                Held::Config(config) => *config,
                _ => return None,
            },
            _ => self.config_subject(id)?.values.config(),
        };
        config
            .spindle
            .as_ref()?
            .changer
            .as_ref()
            .map(|_| pockets::pocket_numbers(&config))
    }

    /// The words of machine `id`'s last pocket pick when it did not end well, with the time it was
    /// told (`ux-notes.md` 11.5, 11.8); `None` while it is on its way, after it was stored, and for
    /// any other config write.
    pub(in crate::session) fn config_pocket_failure(&self, id: &str) -> Option<(String, i64)> {
        let write = self
            .config_links
            .writes
            .get(id)
            .filter(|w| w.key == "pocket")?;
        let line = match &write.state {
            WriteState::Writing => return None,
            WriteState::Changed => "Changed by another owner. Nothing was stored.".to_owned(),
            WriteState::Lost => "Not saved: Connection lost".to_owned(),
            // The config's words for a member, in the tab's own.
            WriteState::Invalid(text) if text == "this app is a member" => {
                "Not saved: Owner required".to_owned()
            }
            WriteState::Invalid(text) if text.is_empty() => "Not saved: Refused".to_owned(),
            WriteState::Invalid(text) => format!("Not saved: {text}"),
        };
        Some((line, write.at_ms))
    }

    /// Forgets the last pocket pick's failure of machine `id`: a table write that starts is the
    /// newer word of the Tools tab (`ux-notes.md` 11.8). A pick on its way, or any other config
    /// write, stays.
    pub(in crate::session) fn config_pocket_failure_forget(&mut self, id: &str) {
        if self
            .config_links
            .writes
            .get(id)
            .is_some_and(|w| w.key == "pocket" && w.state != WriteState::Writing)
        {
            self.config_links.writes.remove(id);
        }
    }

    /// Refuses a pick of `pocket` when it holds another row's number: that row would lose it.
    fn refuse_taken_pocket(
        &self,
        id: &str,
        before: &[u32],
        number: u32,
        pocket: usize,
    ) -> Result<(), String> {
        if let (Some(old), Source::Rows(table)) = (before.get(pocket), self.tool_table_source(id))
            && *old != number
            && let Some(other) = table.tools.iter().find(|r| r.number.get() == *old)
        {
            return Err(format!(
                "Pocket {} holds T{} {}",
                pocket + 1,
                old,
                other.name
            ));
        }
        Ok(())
    }

    /// Picks pocket `pocket` (its list position) for the tool `number`: the pocket takes the number and,
    /// when the number sat in another pocket, that one takes the picked pocket's old number
    /// ([`pockets::pick`]). One `SetMachineConfig` with the config's own `base` waits in
    /// [`Session::machine_config_outgoing_json`]; the table's file is not touched. Nothing else of the
    /// config is rewritten, only the numbers of the pockets that change.
    ///
    /// # Errors
    /// The words when the pick is not made: no connection or config, a member, a block or a write
    /// in flight, no such pocket, or a pocket that holds another row's number.
    pub fn machine_tool_pocket_pick(
        &mut self,
        id: &str,
        number: u32,
        pocket: usize,
    ) -> Result<(), String> {
        let link = self
            .config_links
            .links
            .get(id)
            .ok_or_else(|| "Not connected".to_owned())?;
        if !link.owner {
            return Err("Only an owner changes the tool table.".to_owned());
        }
        if link.unsupported {
            return Err("This machine needs a newer connector".to_owned());
        }
        if self.config_block_stands(id) {
            return Err(format!("{} holds another setup", link.connector));
        }
        if self.config_write_in_flight(id) {
            return Err("Saving".to_owned());
        }
        let Held::Config(config) = self
            .config_held(id, Mode::Spindle)
            .ok_or_else(|| "Not connected".to_owned())?
        else {
            return Err("The connector holds no setup of this machine".to_owned());
        };
        let before = pockets::pocket_numbers(&config);
        self.refuse_taken_pocket(id, &before, number, pocket)?;
        let mut picked = *config;
        pockets::pick(&mut picked, number, pocket).map_err(|refusal| refusal.0)?;
        let after = pockets::pocket_numbers(&picked);
        let link = self
            .config_links
            .links
            .get(id)
            .ok_or_else(|| "Not connected".to_owned())?;
        let mut whole = link.raw.clone().ok_or("Not connected")?;
        patch_pockets(&mut whole, &before, &after)?;
        if whole == link.raw.clone().unwrap_or(Value::Null) {
            return Ok(());
        }
        let base = link.base.clone();
        self.config_links.outgoing = Some(Outgoing {
            id: id.to_owned(),
            config: whole,
            base,
        });
        self.config_links.writes.insert(
            id.to_owned(),
            Write {
                key: "pocket".to_owned(),
                state: WriteState::Writing,
                at_ms: 0,
            },
        );
        Ok(())
    }
}

/// The config `whole` with the tool number of each pocket that differs between `before` and
/// `after` written into its place; nothing else is touched.
fn patch_pockets(whole: &mut Value, before: &[u32], after: &[u32]) -> Result<(), String> {
    for (at, (was, now)) in before.iter().zip(after).enumerate() {
        if was != now {
            let slot = whole
                .get_mut("spindle")
                .and_then(|v| v.get_mut("changer"))
                .and_then(|v| v.get_mut("pockets"))
                .and_then(|v| v.get_mut(at))
                .and_then(|v| v.get_mut("tool"))
                .ok_or("The connector's setup has no such pocket")?;
            *slot = Value::from(*now);
        }
    }
    Ok(())
}
