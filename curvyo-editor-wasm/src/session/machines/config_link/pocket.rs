//! The pocket of a tool row (`specs/cac8` criterion 25, MS23): which tool numbers the magazine of
//! the machine's config holds, and a pick written as one `SetMachineConfig` on the config's `base`.

use curvyo_connector_core::tool_table::pockets;
use serde_json::Value;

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
        let tools = config
            .spindle?
            .changer?
            .pockets
            .iter()
            .map(|p| p.tool)
            .collect();
        Some(tools)
    }

    /// Picks pocket `pocket` (its list position) for the tool `number`: the pocket takes the number and,
    /// when the number sat in another pocket, that one takes the picked pocket's old number
    /// ([`pockets::pick`]). One `SetMachineConfig` with the config's own `base` waits in
    /// [`Session::machine_config_outgoing_json`]; the table's file is not touched. Nothing else of the
    /// config is rewritten, only the numbers of the pockets that change.
    ///
    /// # Errors
    /// The words when the pick is not made: no connection or config, a member, a block or a write
    /// in flight, or no such pocket.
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
        let before = pockets_of(&config);
        let mut picked = *config;
        pockets::pick(&mut picked, number, pocket).map_err(|refusal| refusal.0)?;
        let after = pockets_of(&picked);
        let link = self
            .config_links
            .links
            .get(id)
            .ok_or_else(|| "Not connected".to_owned())?;
        let mut whole = link.raw.clone().ok_or("Not connected")?;
        for (at, (was, now)) in before.iter().zip(&after).enumerate() {
            if was != now {
                whole["spindle"]["changer"]["pockets"][at]["tool"] = Value::from(*now);
            }
        }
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

fn pockets_of(config: &machine_formats_core::gcode::MachineConfig) -> Vec<u32> {
    config
        .spindle
        .as_ref()
        .and_then(|s| s.changer.as_ref())
        .map(|c| c.pockets.iter().map(|p| p.tool).collect())
        .unwrap_or_default()
}
