//! Which of its connector's machines a profile speaks to (`specs/0177` MM13): taken by itself
//! when the connector has one that nobody holds, else picked by the maker.

use curvyo_connector_core::{port_here, same_connector};
use curvyo_library_core::is_machine_id;

use super::super::Session;

impl Session {
    /// A list of `machines` (their ids) came from the connector of the profile `id`: its only
    /// machine is written into every profile on that connector (same address or same room) when
    /// none of them holds a machine yet; an id the connector no longer has counts as held
    /// (criterion 41). Whether a record was written.
    pub fn take_only_machine(&mut self, id: &str, machines: &[String], now_ms: i64) -> bool {
        let [only] = machines else {
            return false;
        };
        let group = self.profiles_on_connector_of(id);
        let held = group
            .iter()
            .filter_map(|id| self.connection_of(id))
            .any(|c| c.machine_id.is_some());
        if held || group.is_empty() {
            return false;
        }
        group
            .iter()
            .filter(|id| self.set_connector_machine(id, only, now_ms))
            .count()
            > 0
    }

    /// The maker's pick of the machine `machine` for the profile `id`; empty for none. A library
    /// write without a step. Whether the record changed.
    pub fn set_connector_machine(&mut self, id: &str, machine: &str, now_ms: i64) -> bool {
        let Some(mut connection) = self.connection_of(id) else {
            return false;
        };
        if !machine.is_empty() && !is_machine_id(machine) {
            return false;
        }
        connection.machine_id = (!machine.is_empty()).then(|| machine.to_owned());
        self.write_connection(id, connection, now_ms)
    }

    /// The profile `id` was paired again (criterion 47): its machine stays, except when the
    /// connector shows a new key and does not have it, for that connector was reset.
    pub fn paired_again(&mut self, id: &str, new_key: bool, machines: &[String], now_ms: i64) {
        let lost = self
            .connection_of(id)
            .and_then(|c| c.machine_id)
            .is_some_and(|held| !machines.contains(&held));
        if new_key && lost {
            for id in self.profiles_on_connector_of(id) {
                let gone = self
                    .connection_of(&id)
                    .and_then(|c| c.machine_id)
                    .is_some_and(|held| !machines.contains(&held));
                if gone {
                    self.set_connector_machine(&id, "", now_ms);
                }
            }
        }
        self.take_only_machine(id, machines, now_ms);
    }

    /// The connector on this computer listens on `port` since its start and has `machines` (their
    /// ids): every profile on it gets the new port and keeps its machine (`specs/0177` criterion
    /// 59). A profile is on it by its machine; by `old_port` too when this app changed the port
    /// from it. Whether a record was written.
    pub fn follow_local_port(
        &mut self,
        port: u16,
        old_port: Option<u16>,
        machines: &[String],
        now_ms: i64,
    ) -> bool {
        let mut moved = false;
        for (id, address) in self.connected_profiles() {
            let (Some(at), Some(mut connection)) = (port_here(&address), self.connection_of(&id))
            else {
                continue;
            };
            let listed = |m: &String| machines.contains(m);
            let ours = connection.machine_id.as_ref().is_some_and(listed) || Some(at) == old_port;
            if ours && at != port {
                connection.connector_address = format!("127.0.0.1:{port}");
                moved |= self.write_connection(&id, connection, now_ms);
            }
        }
        moved
    }

    /// The own profiles of any family on the connector of the profile `id`, itself included;
    /// empty when it has neither an address nor a room.
    fn profiles_on_connector_of(&self, id: &str) -> Vec<String> {
        let Some(own) = self.connection_of(id) else {
            return Vec::new();
        };
        let rooms = self.cloud_rooms();
        let room = rooms.get(id);
        self.connected_profiles()
            .into_iter()
            .filter(|(other, address)| {
                same_connector(&own.connector_address, address)
                    || (room.is_some() && rooms.get(other) == room)
            })
            .map(|(other, _)| other)
            .collect()
    }
}
