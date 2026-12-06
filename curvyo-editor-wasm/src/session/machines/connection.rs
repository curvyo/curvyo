//! The laser, plotter and CNC rows' controller links in the Machines tab (UX unify 4.2, 4.3): the Connection group
//! as a plain library write, and the machine-size offer of `specs/0131` keyed by record id.

use curvyo_document_core::MachineStep;
use curvyo_laser_core::{
    Connection, clamp_address, clamp_baud, clamp_port, is_valid_work_side, machine_size_offer,
};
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

    /// The size the controller of the maker's laser `id` reports, offered while it is usable and
    /// differs from the record's work area (`specs/0131` criteria 1, 3, 4).
    #[must_use]
    pub fn machine_size_offer_of(&self, id: &str, x_mm: f64, y_mm: f64) -> Option<[f64; 2]> {
        let profiles = &self.manufacturing.machine.profiles;
        if !profiles.is_user(id) {
            return None;
        }
        machine_size_offer(profiles.find(id)?.work_area, [x_mm, y_mm])
            .map(|size| [size.width.as_mm(), size.height.as_mm()])
    }

    /// Whether the report is a usable size for the offer row's place.
    #[must_use]
    pub fn machine_size_reported_of(&self, id: &str, x_mm: f64, y_mm: f64) -> bool {
        is_valid_work_side(x_mm)
            && is_valid_work_side(y_mm)
            && self.manufacturing.machine.profiles.is_user(id)
    }

    /// Read from machine in the Machines tab (`specs/0174`): the record takes what the controller
    /// reported (`read_json`, plain numbers) in one step "Read from machine", then the offer to
    /// update the pages. Whether the record changed.
    pub fn read_machine_of(&mut self, id: &str, read_json: &str, now_ms: i64) -> bool {
        let name = Some("Read from machine".to_owned());
        self.machine_step(MachineStep::Edit, name, |this| {
            this.edit_machine_record(id, "read_from_machine", read_json, now_ms)
        })
        .is_ok()
    }

    /// Use machine size in the Machines tab: the record takes the reported size in one step "Use
    /// machine size", then the offer to update the pages (Frage 434 C). Whether it changed.
    pub fn use_machine_size_of(&mut self, id: &str, x_mm: f64, y_mm: f64, now_ms: i64) -> bool {
        let Some([w, h]) = self.machine_size_offer_of(id, x_mm, y_mm) else {
            return false;
        };
        let name = Some("Use machine size".to_owned());
        self.machine_step(MachineStep::Edit, name, |this| {
            this.edit_machine_record(id, "work_area", &format!("{w}x{h}"), now_ms)
        })
        .is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::Session;

    const ORTUR: &str = r#"{"rapid_x":20040,"rapid_y":20040,"acceleration_x":2000,"acceleration_y":1800,"laser_mode":true,"s_max":1000,"travel":[410,400]}"#;

    fn laser_row(s: &Session, id: &str) -> super::super::MachineRowView {
        s.machines_view()
            .sections
            .into_iter()
            .flat_map(|sec| sec.rows)
            .find(|r| r.id == id)
            .unwrap()
    }

    /// Criterion 9: a read is one step, marks what it set, a hand edit clears its mark and wins,
    /// the next read replaces it, and the pages are offered the new size.
    #[test]
    fn read_from_machine_is_one_step_and_hand_edits_win_until_the_next_read() {
        let mut s = Session::new(98_302);
        s.add_page_of_kind("curvyo.laser", None).unwrap();
        let id = s.duplicate_machine("generic-laser", [3; 16], 1).unwrap();
        assert!(s.pick_output_profile(&id));
        let steps = s.undo_len();
        assert!(s.read_machine_of(&id, ORTUR, 2));
        assert_eq!(s.undo_len(), steps + 1);
        let motion = laser_row(&s, &id).motion.unwrap();
        assert_eq!(motion.rapid[0].value, "20040");
        assert_eq!(motion.acceleration[1].value, "1800");
        assert_eq!(motion.acceleration[1].state, "read");
        let width = laser_row(&s, &id)
            .fields
            .into_iter()
            .find(|f| f.key == "width")
            .unwrap();
        assert_eq!((width.value.as_str(), width.state), ("410", Some("read")));
        assert!(
            s.machines_view().follow.is_some(),
            "the pages are offered the size"
        );
        // A hand edit: entered by hand, even typing the number the machine reported.
        s.set_machine_value(&id, "acceleration_y", "1800", 3)
            .unwrap();
        let motion = laser_row(&s, &id).motion.unwrap();
        assert_eq!(motion.acceleration[1].state, "entered");
        assert_eq!(motion.acceleration[0].state, "read");
        assert!(s.read_machine_of(&id, ORTUR, 4));
        assert_eq!(
            laser_row(&s, &id).motion.unwrap().acceleration[1].state,
            "read"
        );
        s.undo();
        assert_eq!(
            laser_row(&s, &id).motion.unwrap().acceleration[1].state,
            "entered"
        );
        // LQ14 A: a hand edit over a read body value reads "entered"; a value never read has none.
        assert!(s.read_machine_of(&id, ORTUR, 5));
        let field = |s: &Session, key: &str| {
            laser_row(s, &id)
                .fields
                .into_iter()
                .find(|f| f.key == key)
                .unwrap()
                .state
        };
        s.set_machine_value(&id, "max_power", "500", 6).unwrap();
        assert_eq!(field(&s, "max_power"), Some("entered"));
        s.set_machine_value(&id, "height", "300", 7).unwrap();
        assert_eq!(
            field(&s, "width"),
            Some("entered"),
            "one mark for the work area"
        );
        assert_eq!(field(&s, "origin"), None);
    }

    #[test]
    fn use_machine_size_is_one_step_on_the_record_and_offers_the_pages() {
        let mut s = Session::new(98_301);
        s.add_page_of_kind("curvyo.laser", None).unwrap();
        let id = s.duplicate_machine("generic-laser", [2; 16], 1).unwrap();
        assert!(s.pick_output_profile(&id));
        assert!(s.machine_size_reported_of(&id, 300.0, 200.0));
        assert_eq!(
            s.machine_size_offer_of(&id, 300.0, 200.0),
            Some([300.0, 200.0])
        );
        assert_eq!(s.machine_size_offer_of("generic-laser", 300.0, 200.0), None);
        let steps = s.undo_len();
        assert!(s.use_machine_size_of(&id, 300.0, 200.0, 2));
        assert_eq!(s.undo_len(), steps + 1);
        assert_eq!(
            s.machine_size_offer_of(&id, 300.0, 200.0),
            None,
            "no offer once equal"
        );
        assert!(s.machines_view().follow.is_some());
        s.undo();
        assert_eq!(
            s.machine_size_offer_of(&id, 300.0, 200.0),
            Some([300.0, 200.0])
        );
    }
}
