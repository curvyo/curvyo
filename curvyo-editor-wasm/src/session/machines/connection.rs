//! The laser, plotter and CNC rows' controller links in the Machines tab (UX unify 4.2, 4.3): the Connection group
//! as a plain library write.

use curvyo_laser_core::{Connection, clamp_address, clamp_baud, clamp_port};
use curvyo_library_core::LibraryWrite;

use super::super::Session;

impl Session {
    /// The connection of the maker's laser `id` (`0026` criterion 9 in the Machines tab): a
    /// library write, no history step and no page follows it. The first notice.
    pub fn set_machine_connection_of(
        &mut self,
        id: &str,
        address: &str,
        port: &str,
        baud: f64,
        now_ms: i64,
    ) -> Option<String> {
        let address = clamp_address(address);
        let port = clamp_port(port);
        let baud = clamp_baud(baud)?;
        let old = self.connection_of(id).unwrap_or_default();
        self.write_connection(
            id,
            old.retyped(address.value, port.value, baud.value),
            now_ms,
        );
        address.notice.or(port.notice).or(baud.notice)
    }

    /// The connection of the maker's machine `id` of any family with one; `None` for a built-in,
    /// an embroidery machine and an unknown id.
    pub(in crate::session) fn connection_of(&self, id: &str) -> Option<Connection> {
        let m = &self.manufacturing;
        if let Some(p) = m.plotter.find(id) {
            Some(p.values.connection.clone())
        } else if let Some(p) = m.cnc.find(id) {
            Some(p.values.connection.clone())
        } else {
            let profiles = &m.machine.profiles;
            profiles
                .find(id)
                .filter(|_| profiles.is_user(id))
                .map(|p| p.connection.clone())
        }
    }

    /// The maker's machines of every family with a connection: id and connector address.
    pub(super) fn connected_profiles(&self) -> Vec<(String, String)> {
        let m = &self.manufacturing;
        let row = |id: &str, c: &Connection| (id.to_owned(), c.connector_address.clone());
        let laser = m.machine.profiles.listed().into_iter();
        laser
            .filter(|p| !p.is_builtin())
            .map(|p| row(&p.id, &p.connection))
            .chain(
                m.plotter
                    .profiles
                    .iter()
                    .map(|p| row(&p.id, &p.values.connection)),
            )
            .chain(
                m.cnc
                    .profiles
                    .iter()
                    .map(|p| row(&p.id, &p.values.connection)),
            )
            .collect()
    }

    /// Writes the connection of the maker's machine `id`: the record again, no history step and
    /// no page follows it (`specs/0159` criterion 92, `specs/0161` criterion 100). Whether it
    /// changed.
    pub(in crate::session) fn write_connection(
        &mut self,
        id: &str,
        connection: Connection,
        now_ms: i64,
    ) -> bool {
        if self.connection_of(id).is_none_or(|old| old == connection) {
            return false;
        }
        let m = &mut self.manufacturing;
        let text = if let Some(mut record) = m.plotter.find(id).cloned() {
            record.values.connection = connection;
            record.modified = now_ms;
            let text = curvyo_cutter_core::write_record(&record);
            m.plotter.put(record);
            text
        } else if let Some(mut record) = m.cnc.find(id).cloned() {
            record.values.connection = connection;
            record.modified = now_ms;
            let text = crate::session::cnc::write_record(&record);
            m.cnc.put(record);
            text
        } else {
            let write = m.machine.profiles.set_connection(id, connection, now_ms);
            let changed = write.is_some();
            if let Some(write) = write {
                m.machine.push_library_write(write);
            }
            return changed;
        };
        m.machine.queue(LibraryWrite::Write {
            id: id.to_owned(),
            text,
        });
        true
    }
}
