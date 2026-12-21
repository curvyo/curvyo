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
        let connection = Connection {
            connector_address: address.value,
            controller_port: port.value,
            baud_rate: baud.value,
        };
        if self.manufacturing.plotter.find(id).is_some() {
            self.set_plotter_connection(id, connection, now_ms);
        } else if self.manufacturing.cnc.find(id).is_some() {
            self.set_cnc_connection(id, connection, now_ms);
        } else {
            let machine = &mut self.manufacturing.machine;
            if let Some(write) = machine.profiles.set_connection(id, connection, now_ms) {
                machine.push_library_write(write);
            }
        }
        address.notice.or(port.notice).or(baud.notice)
    }

    /// The connection of the maker's plotter `id` (`specs/0159` criterion 92): the cutter record
    /// is written again, no history step and no page follows it.
    fn set_plotter_connection(&mut self, id: &str, connection: Connection, now_ms: i64) {
        let plotter = &mut self.manufacturing.plotter;
        let Some(mut record) = plotter.find(id).cloned() else {
            return;
        };
        if record.values.connection == connection {
            return;
        }
        record.values.connection = connection;
        record.modified = now_ms;
        let text = curvyo_cutter_core::write_record(&record);
        plotter.put(record);
        self.manufacturing.machine.queue(LibraryWrite::Write {
            id: id.to_owned(),
            text,
        });
    }

    /// The connection of the maker's CNC machine `id` (`specs/0161` criterion 100): the record is
    /// written again, no history step and no page follows it.
    fn set_cnc_connection(&mut self, id: &str, connection: Connection, now_ms: i64) {
        let cnc = &mut self.manufacturing.cnc;
        let Some(mut record) = cnc.find(id).cloned() else {
            return;
        };
        if record.values.connection == connection {
            return;
        }
        record.values.connection = connection;
        record.modified = now_ms;
        let text = crate::session::cnc::write_record(&record);
        cnc.put(record);
        self.manufacturing.machine.queue(LibraryWrite::Write {
            id: id.to_owned(),
            text,
        });
    }
}
