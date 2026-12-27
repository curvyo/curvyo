//! Routes the edit of a row of `ux-notes.md` 2.1 on a moved machine to the connector as a
//! `SetMachineConfig` (S1b-C14, S1b-C27), or refuses it where the rows are read-only.

use super::outputs::AirWhole;
use super::rows::is_row_key;
use super::section::{Held, Values};
use super::{Outgoing, Queued, Write, WriteState};
use crate::session::Session;
use crate::session::machines::values;

impl Session {
    /// The edit `key` of machine `id` from the typed `text`, when it belongs to the connector:
    /// `None` for a row that stays the profile's or a machine whose connector holds none for its
    /// mode (the copy is edited as today, Frage hcqq B); otherwise the answer of
    /// [`Session::edit_machine_record`], with the record untouched. A refused edit (a member, the
    /// block of 2.3, a config this Curvyo cannot read) answers with its cause; an edit that
    /// changes a row waits in [`Session::machine_config_outgoing_json`], one made while a write is
    /// in flight waits behind it. An edit that leaves the connector's section as it is goes to
    /// the record as today (`None`). No History step is made, because no record
    /// changes.
    pub(in crate::session) fn route_config_edit(
        &mut self,
        id: &str,
        key: &str,
        text: &str,
    ) -> Option<Result<Option<String>, String>> {
        let subject = self.config_subject(id)?;
        if !is_row_key(subject.values.mode(), key) {
            return None;
        }
        let link = self.config_links.links.get(id)?;
        let (owner, connector) = (link.owner, link.connector.clone());
        match self.config_held(id, subject.values.mode())? {
            Held::Absent => return None,
            Held::Newer | Held::Unreadable(_) => {
                return Some(Err("Needs a newer Curvyo to edit".to_owned()));
            }
            Held::Config(_) => {}
        }
        if !owner {
            return Some(Err("This app is a member".to_owned()));
        }
        if self.config_block_stands(id) {
            return Some(Err(format!("{connector} holds another setup")));
        }
        // One write in flight per machine: the next edit is built on the copy and `base` the
        // stored one leaves.
        let in_flight = self.config_write_in_flight(id);
        if in_flight {
            self.config_links.queued.push(Queued {
                id: id.to_owned(),
                key: key.to_owned(),
                text: text.to_owned(),
            });
            return Some(Ok(None));
        }
        let (next, notice) = match self.config_edited(id, &subject.values, key, text) {
            Ok(done) => done,
            Err(message) => return Some(Err(message)),
        };
        let link = self.config_links.links.get(id)?;
        let raw = link.raw.clone()?;
        let whole = match self.config_air_output_whole(id, &raw, &subject.values, &next) {
            // A laser machine whose connector reads format 2: the air goes as an output (S2-C15).
            AirWhole::Write(whole) => whole,
            AirWhole::Unchanged => return None,
            AirWhole::NotApplicable => {
                let section = next.section();
                if section == subject.values.section() {
                    // Nothing the connector holds changes (an air pump added with no add-on, a
                    // hook's output): the record takes the edit as today.
                    return None;
                }
                let mut whole = raw;
                whole[subject.values.mode().key()] = section;
                whole
            }
        };
        let link = self.config_links.links.get(id)?;
        self.config_links.outgoing = Some(Outgoing {
            id: id.to_owned(),
            config: whole,
            base: link.base.clone(),
        });
        self.config_links.writes.insert(
            id.to_owned(),
            Write {
                key: key.to_owned(),
                state: WriteState::Writing,
                at_ms: 0,
            },
        );
        Some(Ok(notice))
    }

    /// The values with the edit applied, as the record's own edit would make them.
    fn config_edited(
        &self,
        id: &str,
        values: &Values,
        key: &str,
        text: &str,
    ) -> Result<(Values, Option<String>), String> {
        match values {
            Values::Laser(_) => {
                let profile = self
                    .manufacturing
                    .machine
                    .profiles
                    .find(id)
                    .cloned()
                    .ok_or_else(String::new)?;
                let (next, notice) = values::edit_laser(profile, key, text)?;
                Ok((Values::Laser(Box::new(next.values)), notice))
            }
            Values::Cnc(v) => {
                let next = values::edit_cnc((**v).clone(), key, text)?;
                Ok((Values::Cnc(Box::new(next)), None))
            }
        }
    }
}
