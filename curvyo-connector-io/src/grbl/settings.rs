//! GRBL's `$$` settings as read at identify (`specs/0127` G19) and by every later read.

use std::collections::BTreeMap;

use curvyo_connector_core::{ControllerSettings, JogAxis, SettingKey, SettingText, SettingsTable};

use crate::grbl::texts::millimetres;

/// Millimetres per inch.
const INCH: f64 = 25.4;

/// The settings GRBL printed, by number.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    values: BTreeMap<u16, String>,
}

impl Settings {
    /// Takes one `$<n>=<value>` line.
    pub fn set(&mut self, number: u16, value: &str) {
        self.values.insert(number, value.to_owned());
    }

    /// Whether no `$<n>=` line has been read.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    fn number(&self, n: u16) -> Option<f64> {
        self.values.get(&n)?.trim().parse().ok()
    }

    /// Whether homing is enabled, `$22`, when the controller printed it.
    #[must_use]
    pub fn homing_enabled(&self) -> Option<bool> {
        self.number(22).map(|v| v != 0.0)
    }

    /// Laser mode, `$32`.
    #[must_use]
    pub fn laser_mode(&self) -> Option<bool> {
        self.number(32).map(|v| v != 0.0)
    }

    /// Laser mode as a frame's power needs it (`specs/0140` criterion 2, ADR zc4t decision 4):
    /// `$32=1` exactly; grblHAL's `$32=2` is lathe mode, where `M4` is no dynamic power.
    #[must_use]
    pub fn frame_laser_mode(&self) -> Option<bool> {
        self.values
            .get(&32)
            .map(|v| v.trim().parse::<u32>() == Ok(1))
    }

    /// The S value of full power, `$30`, rounded.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped just before
    pub fn s_max(&self) -> Option<u32> {
        self.number(30)
            .filter(|v| v.is_finite() && *v >= 0.0)
            // invariant: a finite, non-negative value below 2^32 after the clamp.
            .map(|v| v.round().min(f64::from(u32::MAX)) as u32)
    }

    /// The travel of X and Y in millimetres, `$130` and `$131`, always millimetres whatever `$13`
    /// says; a value that is not finite (JSON cannot carry it) or not above 0 (a non-GRBL
    /// firmware's) is no value.
    #[must_use]
    pub fn travel(&self) -> Option<[f64; 2]> {
        let size = |n| self.number(n).filter(|v| v.is_finite() && *v > 0.0);
        Some([size(130)?, size(131)?])
    }

    /// The travel of Z in millimetres, `$132`; a value that is not finite or not above 0 is no
    /// value.
    #[must_use]
    pub fn travel_z(&self) -> Option<f64> {
        self.number(132).filter(|v| v.is_finite() && *v > 0.0)
    }

    /// The homing direction mask, `$23`: bit 0 for X, bit 1 for Y.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped just before
    pub fn homing_dir_mask(&self) -> u8 {
        // invariant: a finite value clamped to 0..=255.
        self.number(23)
            .filter(|v| v.is_finite())
            .map_or(0, |v| v.clamp(0.0, 255.0) as u8)
    }

    /// The jog's cap: the controller's maximum rate on `axis` in millimetres a minute, `$110` to
    /// `$112`; a value that is not finite or not above 0 is no value.
    #[must_use]
    pub fn max_rate(&self, axis: JogAxis) -> Option<f64> {
        let number = match axis {
            JogAxis::X => 110,
            JogAxis::Y => 111,
            JogAxis::Z => 112,
        };
        self.number(number).filter(|v| v.is_finite() && *v > 0.0)
    }

    /// The length of one motor step of X, Y and Z (`1 / $100` to `$102`), when it is known.
    #[must_use]
    pub fn step_length(&self) -> [Option<f64>; 3] {
        [100, 101, 102].map(|n| {
            self.number(n)
                .filter(|v| v.is_finite() && *v > 0.0)
                .map(|steps| 1.0 / steps)
        })
    }

    /// Whether status reports are in inches, `$13`.
    #[must_use]
    pub fn reports_inches(&self) -> bool {
        self.number(13).is_some_and(|v| v != 0.0)
    }

    /// A reported position in millimetres.
    #[must_use]
    pub fn to_mm(&self, value: f64) -> f64 {
        if self.reports_inches() {
            value * INCH
        } else {
            value
        }
    }

    /// Every setting as the table the protocol carries; a value that is no printable text is left
    /// out.
    #[must_use]
    pub fn to_table(&self) -> SettingsTable {
        let mut table = SettingsTable::default();
        for (number, value) in &self.values {
            if let Ok(text) = SettingText::new(value) {
                table.insert(SettingKey::of(*number), text);
            }
        }
        table
    }

    /// The typed subset of the settings as the protocol carries it.
    #[must_use]
    pub fn to_wire(&self) -> ControllerSettings {
        ControllerSettings::from_table(&self.to_table())
    }

    /// [`Self::to_wire`] for the `Welcome` and the status of the machine: with whether it homes
    /// (`$22`), which Continue job's Machine step needs and a settings read does not carry.
    #[must_use]
    pub fn to_welcome(&self) -> ControllerSettings {
        ControllerSettings {
            homing: self.homing_enabled(),
            ..self.to_wire()
        }
    }

    /// The terminal's identify line after "GRBL 1.1h on /dev/ttyUSB0: " (UX notes section 10).
    #[must_use]
    pub fn summary(&self) -> String {
        let mut parts = Vec::new();
        if let Some(on) = self.laser_mode() {
            parts.push(format!("laser mode {}", if on { "on" } else { "off" }));
        }
        if let Some(s) = self.s_max() {
            parts.push(format!("max power {s}"));
        }
        if let Some([x, y]) = self.travel() {
            parts.push(format!("travel {} x {} mm", millimetres(x), millimetres(y)));
        }
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_values_the_controller_line_shows() {
        let mut s = Settings::default();
        assert_eq!(s.to_wire().laser_mode, None);
        s.set(32, "1");
        s.set(30, "999.6");
        s.set(130, "406.400");
        s.set(131, "304.8");
        s.set(13, "0");
        assert_eq!(s.to_welcome().homing, None);
        s.set(22, "1");
        assert_eq!(s.to_welcome().homing, Some(true));
        assert_eq!(
            s.to_wire().homing,
            None,
            "a settings read does not carry it"
        );
        assert_eq!(s.laser_mode(), Some(true));
        assert_eq!(s.s_max(), Some(1000));
        assert_eq!(s.travel(), Some([406.4, 304.8]));
        assert!(!s.reports_inches());
        assert_eq!(
            s.summary(),
            "laser mode on, max power 1000, travel 406.4 x 304.8 mm"
        );
        s.set(13, "1");
        assert!((s.to_mm(1.0) - 25.4).abs() < 1e-9);
        s.set(32, "0");
        assert_eq!(s.laser_mode(), Some(false));
    }

    #[test]
    fn frame_power_reads_laser_mode_as_32_equal_to_1_exactly() {
        let mut s = Settings::default();
        assert_eq!(s.frame_laser_mode(), None);
        s.set(32, "1");
        assert_eq!(s.frame_laser_mode(), Some(true));
        // grblHAL's lathe mode: `M4` is no dynamic power there.
        s.set(32, "2");
        assert_eq!(s.frame_laser_mode(), Some(false));
        s.set(32, "0");
        assert_eq!(s.frame_laser_mode(), Some(false));
    }

    #[test]
    fn a_travel_of_zero_or_below_is_no_travel() {
        let mut s = Settings::default();
        s.set(130, "-400");
        s.set(131, "300");
        assert_eq!(s.travel(), None);
        s.set(130, "0");
        assert_eq!(s.travel(), None);
        s.set(130, "400");
        s.set(131, "-0.5");
        assert_eq!(s.travel(), None);
        s.set(131, "300");
        assert_eq!(s.travel(), Some([400.0, 300.0]));
    }

    #[test]
    fn the_homing_mask_and_the_axis_rates_are_read() {
        use curvyo_connector_core::JogAxis;
        let mut s = Settings::default();
        assert_eq!(s.homing_dir_mask(), 0);
        assert_eq!(s.max_rate(JogAxis::X), None);
        s.set(23, "3");
        s.set(110, "5000.000");
        s.set(111, "0");
        assert_eq!(s.homing_dir_mask(), 3);
        assert_eq!(s.max_rate(JogAxis::X), Some(5000.0));
        assert_eq!(s.max_rate(JogAxis::Y), None, "a zero rate is no cap");
    }

    #[test]
    fn a_travel_that_is_not_finite_is_none_and_inches_do_not_convert_it() {
        let mut s = Settings::default();
        s.set(130, "inf");
        s.set(131, "300");
        assert_eq!(s.travel(), None);
        s.set(130, "NaN");
        assert_eq!(s.travel(), None);
        s.set(130, "400");
        s.set(131, "850");
        s.set(13, "1");
        assert_eq!(s.travel(), Some([400.0, 850.0]));
        s.set(131, "");
        assert_eq!(s.travel(), None);
    }
}
