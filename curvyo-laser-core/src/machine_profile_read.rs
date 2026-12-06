//! Takes a controller read into a profile (`specs/0174` J17, Frage 549 C): Rapid and
//! Acceleration X and Y, laser mode, max power and the work area from the travel, each marked
//! "read from the machine" until a hand edit. Pure; nothing here can write a `$` setting.

use curvyo_document_core::DocumentSize;

use crate::machine_profile::{
    Acceleration, FeedRate, MachineProfile, PowerValue, is_valid_work_side,
};

/// A profile field a read can set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReadField {
    /// Rapid along X (`$110`).
    RapidX,
    /// Rapid along Y (`$111`).
    RapidY,
    /// Acceleration along X (`$120`).
    AccelerationX,
    /// Acceleration along Y (`$121`).
    AccelerationY,
    /// Laser mode (`$32`).
    LaserMode,
    /// Max power (`$30`).
    MaxPower,
    /// The work area (`$130`, `$131`).
    WorkArea,
}

impl ReadField {
    /// Every field, in record order.
    pub const ALL: [Self; 7] = [
        Self::RapidX,
        Self::RapidY,
        Self::AccelerationX,
        Self::AccelerationY,
        Self::LaserMode,
        Self::MaxPower,
        Self::WorkArea,
    ];

    /// The name the record stores.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::RapidX => "rapid_x",
            Self::RapidY => "rapid_y",
            Self::AccelerationX => "acceleration_x",
            Self::AccelerationY => "acceleration_y",
            Self::LaserMode => "laser_mode",
            Self::MaxPower => "max_power",
            Self::WorkArea => "work_area",
        }
    }

    /// The field a stored name spells.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|f| f.name() == name)
    }
}

/// What the controller reported, as plain numbers; `None` for what it did not report.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Deserialize)]
#[serde(default)]
pub struct ReadValues {
    /// `$110` in mm/min.
    pub rapid_x: Option<f64>,
    /// `$111` in mm/min.
    pub rapid_y: Option<f64>,
    /// `$120` in mm/s².
    pub acceleration_x: Option<f64>,
    /// `$121` in mm/s².
    pub acceleration_y: Option<f64>,
    /// `$32`.
    pub laser_mode: Option<bool>,
    /// `$30`, the S value of full power.
    pub s_max: Option<u32>,
    /// `$130` and `$131` in mm.
    pub travel: Option<[f64; 2]>,
}

/// What a read did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReadOutcome {
    /// The fields the read set (a value equal to the old one still counts: it is now "read").
    pub taken: Vec<ReadField>,
    /// The values left alone, each named ("$110 not reported", "$30=0 out of range").
    pub skipped: Vec<String>,
}

/// The whole number of `v` when it fits `min..=max`.
fn whole(v: f64, min: u32, max: u32) -> Option<u64> {
    let n = v.round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // inside min..=max, both u32
    let whole = n as u64;
    (n.is_finite() && n >= f64::from(min) && n <= f64::from(max)).then_some(whole)
}

/// Takes `read` into `profile`: every reported value in range is set and marked; an absent or
/// out-of-range one leaves the field and its mark as they were (criterion 9). Never touches the
/// connection, the origin or any other value.
pub fn take_read(profile: &mut MachineProfile, read: &ReadValues) -> ReadOutcome {
    let mut out = ReadOutcome::default();
    let mut take = |field: ReadField, ok: bool, label: &str, reported: bool| {
        if ok {
            out.taken.push(field);
        } else if reported {
            out.skipped.push(format!("{label} out of range"));
        } else {
            out.skipped.push(format!("{label} not reported"));
        }
        ok
    };
    let v = &mut profile.values;
    let rapid = |x: Option<f64>| x.and_then(|x| whole(x, FeedRate::MIN, FeedRate::MAX));
    let accel = |x: Option<f64>| x.and_then(|x| whole(x, Acceleration::MIN, Acceleration::MAX));
    let (rx, ry) = (rapid(read.rapid_x), rapid(read.rapid_y));
    if take(
        ReadField::RapidX,
        rx.is_some(),
        "$110",
        read.rapid_x.is_some(),
    ) {
        v.rapid_x = rx.and_then(FeedRate::new);
    }
    if take(
        ReadField::RapidY,
        ry.is_some(),
        "$111",
        read.rapid_y.is_some(),
    ) {
        v.rapid_y = ry.and_then(FeedRate::new);
    }
    let (ax, ay) = (accel(read.acceleration_x), accel(read.acceleration_y));
    if take(
        ReadField::AccelerationX,
        ax.is_some(),
        "$120",
        read.acceleration_x.is_some(),
    ) {
        v.acceleration_x = ax.and_then(Acceleration::new);
    }
    if take(
        ReadField::AccelerationY,
        ay.is_some(),
        "$121",
        read.acceleration_y.is_some(),
    ) {
        v.acceleration_y = ay.and_then(Acceleration::new);
    }
    if let Some(on) = read.laser_mode {
        take(ReadField::LaserMode, true, "$32", true);
        v.laser_mode = on;
    } else {
        take(ReadField::LaserMode, false, "$32", false);
    }
    let power = read.s_max.and_then(|s| PowerValue::new(u64::from(s)));
    if take(
        ReadField::MaxPower,
        power.is_some(),
        "$30",
        read.s_max.is_some(),
    ) {
        v.max_power = power.unwrap_or(v.max_power);
    }
    let area = read
        .travel
        .filter(|t| t.iter().all(|&side| is_valid_work_side(side)));
    if take(
        ReadField::WorkArea,
        area.is_some(),
        "$130/$131",
        read.travel.is_some(),
    ) && let Some([w, h]) = area
    {
        profile.work_area = DocumentSize::from_mm(w, h);
    }
    for field in &out.taken {
        profile.entered_over_read.remove(field);
        profile.read_from_machine.insert(*field);
    }
    out
}

impl MachineProfile {
    /// A hand edit of `field`: its value is now entered by hand (criterion 9).
    pub fn entered_by_hand(&mut self, field: ReadField) {
        if self.read_from_machine.remove(&field) {
            self.entered_over_read.insert(field);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ortur() -> ReadValues {
        ReadValues {
            rapid_x: Some(20040.0),
            rapid_y: Some(20040.0),
            acceleration_x: Some(2000.0),
            acceleration_y: Some(1800.0),
            laser_mode: Some(true),
            s_max: Some(1000),
            travel: Some([410.0, 400.0]),
        }
    }

    #[test]
    fn a_read_fills_and_marks_every_reported_field() {
        let mut p = MachineProfile::generic_laser();
        let out = take_read(&mut p, &ortur());
        assert_eq!(out.taken.len(), 7);
        assert_eq!(out.skipped.len(), 0);
        assert_eq!(p.values.rapid_x, FeedRate::new(20040));
        assert_eq!(p.values.acceleration_y, Acceleration::new(1800));
        assert_eq!(p.values.max_power.get(), 1000);
        assert!((p.work_area.width.as_mm() - 410.0).abs() < 1e-9);
        assert_eq!(p.read_from_machine.len(), 7);
    }

    /// Criterion 25: a GRBL 1.1 answer without Z values and with other numbers.
    #[test]
    fn a_second_read_with_other_values_replaces_them() {
        let mut p = MachineProfile::generic_laser();
        take_read(&mut p, &ortur());
        let grbl11 = ReadValues {
            rapid_x: Some(6000.0),
            rapid_y: Some(6000.0),
            acceleration_x: Some(500.0),
            acceleration_y: Some(400.0),
            laser_mode: Some(true),
            s_max: Some(255),
            travel: Some([300.0, 200.0]),
        };
        take_read(&mut p, &grbl11);
        assert_eq!(p.values.rapid_y, FeedRate::new(6000));
        assert_eq!(p.values.acceleration_x, Acceleration::new(500));
    }

    #[test]
    fn a_hand_edit_clears_its_mark_and_the_next_read_replaces_it() {
        let mut p = MachineProfile::generic_laser();
        take_read(&mut p, &ortur());
        p.values.acceleration_y = Acceleration::new(1500);
        p.entered_by_hand(ReadField::AccelerationY);
        assert!(!p.read_from_machine.contains(&ReadField::AccelerationY));
        assert_eq!(p.read_from_machine.len(), 6);
        take_read(&mut p, &ortur());
        assert_eq!(p.values.acceleration_y, Acceleration::new(1800));
        assert!(p.read_from_machine.contains(&ReadField::AccelerationY));
    }

    /// LQ14 A: a hand edit that overrides a read value is remembered as "entered over a read";
    /// a value never read shows nothing; the next read clears it.
    #[test]
    fn a_hand_edit_over_a_read_value_is_remembered_until_the_next_read() {
        let mut p = MachineProfile::generic_laser();
        p.entered_by_hand(ReadField::MaxPower);
        assert!(p.entered_over_read.is_empty(), "never read: no line");
        take_read(&mut p, &ortur());
        p.entered_by_hand(ReadField::MaxPower);
        assert!(p.entered_over_read.contains(&ReadField::MaxPower));
        take_read(&mut p, &ortur());
        assert!(p.entered_over_read.is_empty());
        assert!(p.read_from_machine.contains(&ReadField::MaxPower));
    }

    #[test]
    fn absent_and_out_of_range_values_keep_field_and_mark_and_are_named() {
        let mut p = MachineProfile::generic_laser();
        take_read(&mut p, &ortur());
        let before = p.clone();
        let out = take_read(
            &mut p,
            &ReadValues {
                rapid_x: Some(0.0),
                acceleration_x: Some(5.0),
                s_max: Some(0),
                travel: Some([0.0, 400.0]),
                ..ReadValues::default()
            },
        );
        assert_eq!(out.taken.len(), 0);
        assert!(out.skipped.contains(&"$110 out of range".to_owned()));
        assert!(out.skipped.contains(&"$111 not reported".to_owned()));
        assert!(out.skipped.contains(&"$130/$131 out of range".to_owned()));
        assert_eq!(p, before);
    }
}
