//! Reads the machine, laser, CNC, connection, tool-change and settings tables of one database entry.

use std::collections::BTreeMap;

use toml::{Table, Value};

use super::{Reader, Res, join};
use crate::machine_db::entry::{
    Baud, CncTable, ConnectionTable, Kind, LaserTable, MachineTable, MmPerMin, Nanometres,
    Scenario, SettingNumber, Sourced, ToolChangeTable, Transport, Watts,
};
use crate::millimetres::Millimetres;
use crate::settings_units::Rpm;

const MACHINE_KEYS: &[&str] = &["kind", "controller", "work_area", "max_speed", "homing"];
const LASER_KEYS: &[&str] = &["optical_power_w", "wavelength_nm", "s_max", "air_assist"];
const CNC_KEYS: &[&str] = &["z_travel", "spindle_rpm", "table"];
const CONNECTION_KEYS: &[&str] = &["transport", "baud"];
const TOOL_CHANGE_KEYS: &[&str] = &["scenario", "sensor"];

impl Reader<'_> {
    pub(super) fn machine(&self, path: &str, table: &Table) -> Res<MachineTable> {
        self.keys(path, table, MACHINE_KEYS)?;
        let mut out = MachineTable::default();
        for (key, raw) in table {
            let at = join(path, key);
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            match key.as_str() {
                "kind" => {
                    let kind = match v.as_str() {
                        Some("laser") => Kind::Laser,
                        Some("cnc") => Kind::Cnc,
                        _ => return Err(self.err(&at, "must be \"laser\" or \"cnc\"")),
                    };
                    out.kind = Some(stated.wrap(kind));
                }
                "controller" => {
                    out.controller = Some(stated.wrap(self.id_text(&at, v, 1, 48)?));
                }
                "work_area" => {
                    out.work_area = Some(stated.wrap(self.pair(&at, v, |n| self.extent(&at, n))?));
                }
                "max_speed" => {
                    out.max_speed = Some(stated.wrap(MmPerMin(self.not_negative(&at, v)?)));
                }
                _ => out.homing = Some(stated.wrap(self.boolean(&at, v)?)),
            }
        }
        Ok(out)
    }

    pub(super) fn laser(&self, path: &str, table: &Table) -> Res<LaserTable> {
        self.keys(path, table, LASER_KEYS)?;
        let mut out = LaserTable::default();
        for (key, raw) in table {
            let at = join(path, key);
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            match key.as_str() {
                "optical_power_w" => {
                    out.optical_power = Some(stated.wrap(Watts(self.positive(&at, v)?)));
                }
                "wavelength_nm" => {
                    out.wavelength = Some(stated.wrap(Nanometres(self.positive(&at, v)?)));
                }
                "s_max" => out.s_max = Some(stated.wrap(Rpm(self.not_negative(&at, v)?))),
                _ => out.air_assist = Some(stated.wrap(self.boolean(&at, v)?)),
            }
        }
        Ok(out)
    }

    pub(super) fn positive(&self, path: &str, value: &Value) -> Res<f64> {
        let n = self.number(path, value)?;
        if n > 0.0 {
            Ok(n)
        } else {
            Err(self.err(path, "must be more than 0"))
        }
    }

    pub(super) fn cnc(&self, path: &str, table: &Table) -> Res<CncTable> {
        self.keys(path, table, CNC_KEYS)?;
        let mut out = CncTable::default();
        for (key, raw) in table {
            let at = join(path, key);
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            match key.as_str() {
                "z_travel" => out.z_travel = Some(stated.wrap(self.extent(&at, v)?)),
                "spindle_rpm" => {
                    let range = self.pair(&at, v, |n| Ok(Rpm(self.not_negative(&at, n)?)))?;
                    if range[0] > range[1] {
                        return Err(self.err(&at, "the lowest speed is above the highest"));
                    }
                    out.spindle_rpm = Some(stated.wrap(range));
                }
                _ => out.table = Some(stated.wrap(self.pair(&at, v, |n| self.extent(&at, n))?)),
            }
        }
        Ok(out)
    }

    pub(super) fn connection(&self, path: &str, table: &Table) -> Res<ConnectionTable> {
        self.keys(path, table, CONNECTION_KEYS)?;
        let mut out = ConnectionTable::default();
        for (key, raw) in table {
            let at = join(path, key);
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            if key == "transport" {
                let transport = match v.as_str() {
                    Some("usb-serial") => Transport::UsbSerial,
                    Some("tcp") => Transport::Tcp,
                    Some("wifi") => Transport::Wifi,
                    _ => return Err(self.err(&at, "must be usb-serial, tcp or wifi")),
                };
                out.transport = Some(stated.wrap(transport));
            } else {
                let baud = v
                    .as_integer()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| self.err(&at, "must be a whole number above 0"))?;
                out.baud = Some(stated.wrap(Baud(baud)));
            }
        }
        Ok(out)
    }

    pub(super) fn tool_change(&self, path: &str, table: &Table) -> Res<ToolChangeTable> {
        self.keys(path, table, TOOL_CHANGE_KEYS)?;
        let mut out = ToolChangeTable::default();
        for (key, raw) in table {
            let at = join(path, key);
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            if key == "scenario" {
                let scenario = match v.as_str() {
                    Some("manual") => Scenario::Manual,
                    Some("sensor") => Scenario::Sensor,
                    Some("plate") => Scenario::Plate,
                    Some("changer") => Scenario::Changer,
                    _ => return Err(self.err(&at, "must be manual, sensor, plate or changer")),
                };
                out.scenario = Some(stated.wrap(scenario));
            } else {
                let place = match v.as_array().map(Vec::as_slice) {
                    Some([x, y, z]) => [x, y, z],
                    _ => return Err(self.err(&at, "must be a list of three numbers")),
                };
                let mut at_axis = [Millimetres(0.0); 3];
                for (slot, value) in at_axis.iter_mut().zip(place) {
                    *slot = Millimetres(self.number(&at, value)?);
                }
                out.sensor = Some(stated.wrap(at_axis));
            }
        }
        Ok(out)
    }

    pub(super) fn settings(
        &self,
        path: &str,
        table: &Table,
    ) -> Res<BTreeMap<u16, Sourced<SettingNumber>>> {
        let mut out = BTreeMap::new();
        for (key, raw) in table {
            let at = join(path, key);
            let number = key
                .strip_prefix('$')
                .and_then(|n| n.parse::<u16>().ok())
                .filter(|_| key[1..].bytes().all(|b| b.is_ascii_digit()))
                .ok_or_else(|| self.err(&at, "unknown key: a setting is written \"$n\""))?;
            let stated = self.sourced(&at, raw)?;
            let v = stated.v;
            out.insert(number, stated.wrap(SettingNumber(self.number(&at, v)?)));
        }
        Ok(out)
    }
}
