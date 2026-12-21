//! Takes the controller's reported settings into a profile and says what a take would change
//! (`specs/0174` J17, `specs/cac8`): Rapid and Acceleration X and Y, laser mode, max power, the
//! work area from the travel and the travel last taken, each marked "read from the machine"
//! until a hand edit. Pure; nothing here can write a `$` setting.

use curvyo_document_core::{DocumentSize, Length, area_after, lengths_apart, sizes_apart};

use crate::machine_profile::{
    Acceleration, FeedRate, MachineProfile, PowerValue, ProfileValues, is_valid_work_side,
};

/// A profile field a take can set or a difference can name.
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
    /// The travel of X last taken (`$130`); a difference only, never a mark.
    TravelX,
    /// The travel of Y last taken (`$131`); a difference only, never a mark.
    TravelY,
}

impl ReadField {
    /// The fields a record can mark as read from the machine, in record order.
    pub const MARKED: [Self; 7] = [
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
            Self::TravelX => "travel_x",
            Self::TravelY => "travel_y",
        }
    }

    /// The markable field a stored name spells; a travel is never marked.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::MARKED.into_iter().find(|f| f.name() == name)
    }
}

/// What the controller reported, as plain numbers; `None` for what it did not report.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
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

/// What a take did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReadOutcome {
    /// The fields the take set (a value equal to the old one still counts: it is now "read").
    pub taken: Vec<ReadField>,
}

/// A value of a difference row, in the unit its field has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Amount {
    /// The work area.
    Size(DocumentSize),
    /// A travel.
    Length(Length),
    /// A rapid rate in mm/min.
    Rate(FeedRate),
    /// An acceleration in mm/s².
    Acceleration(Acceleration),
    /// The S value of full power.
    Power(PowerValue),
    /// Laser mode on or off.
    Mode(bool),
}

/// One field where Curvyo's machine differs from the controller: what a take would change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difference {
    /// The field.
    pub field: ReadField,
    /// What the profile holds now.
    pub curvyo: Amount,
    /// What the take would write.
    pub machine: Amount,
}

/// The whole number of `v` when it fits `min..=max`.
fn whole(v: f64, min: u32, max: u32) -> Option<u64> {
    let n = v.round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // inside min..=max, both u32
    let whole = n as u64;
    (n.is_finite() && n >= f64::from(min) && n <= f64::from(max)).then_some(whole)
}

/// Takes `read` into `profile`: every reported value in range is set and marked; an absent or
/// out-of-range one leaves the field and its mark as they were (criterion 9). The work area
/// follows the travel unless it is smaller on purpose, and the travel taken is remembered.
/// Never touches the connection, the origin or any other value.
pub fn take_from_machine(profile: &mut MachineProfile, read: &ReadValues) -> ReadOutcome {
    let mut out = ReadOutcome::default();
    let v = &mut profile.values;
    let rapid = |x: Option<f64>| x.and_then(|x| whole(x, FeedRate::MIN, FeedRate::MAX));
    let accel = |x: Option<f64>| x.and_then(|x| whole(x, Acceleration::MIN, Acceleration::MAX));
    if let Some(rate) = rapid(read.rapid_x).and_then(FeedRate::new) {
        v.rapid_x = Some(rate);
        out.taken.push(ReadField::RapidX);
    }
    if let Some(rate) = rapid(read.rapid_y).and_then(FeedRate::new) {
        v.rapid_y = Some(rate);
        out.taken.push(ReadField::RapidY);
    }
    if let Some(a) = accel(read.acceleration_x).and_then(Acceleration::new) {
        v.acceleration_x = Some(a);
        out.taken.push(ReadField::AccelerationX);
    }
    if let Some(a) = accel(read.acceleration_y).and_then(Acceleration::new) {
        v.acceleration_y = Some(a);
        out.taken.push(ReadField::AccelerationY);
    }
    if let Some(on) = read.laser_mode {
        v.laser_mode = on;
        out.taken.push(ReadField::LaserMode);
    }
    if let Some(power) = read.s_max.and_then(|s| PowerValue::new(u64::from(s))) {
        v.max_power = power;
        out.taken.push(ReadField::MaxPower);
    }
    let travel = read
        .travel
        .filter(|t| t.iter().all(|&side| is_valid_work_side(side)))
        .map(|[w, h]| DocumentSize::from_mm(w, h));
    if let Some(travel) = travel {
        let (area, followed) = area_after(profile.work_area, profile.travel_taken, travel);
        profile.work_area = area;
        profile.travel_taken = Some(travel);
        // A work area the maker made smaller on purpose is not "from the machine".
        if followed {
            out.taken.push(ReadField::WorkArea);
        }
    }
    for field in &out.taken {
        profile.entered_over_read.remove(field);
        profile.read_from_machine.insert(*field);
    }
    out
}

/// The rows of the work area and the travel last taken, between `profile` and its `taken` copy.
fn area_rows(profile: &MachineProfile, taken: &MachineProfile) -> Vec<Difference> {
    let mut rows = Vec::new();
    if sizes_apart(profile.work_area, taken.work_area) {
        rows.push(Difference {
            field: ReadField::WorkArea,
            curvyo: Amount::Size(profile.work_area),
            machine: Amount::Size(taken.work_area),
        });
    }
    if let (Some(before), Some(after)) = (profile.travel_taken, taken.travel_taken) {
        for (field, old, new) in [
            (ReadField::TravelX, before.width, after.width),
            (ReadField::TravelY, before.height, after.height),
        ] {
            if lengths_apart(old, new) {
                rows.push(Difference {
                    field,
                    curvyo: Amount::Length(old),
                    machine: Amount::Length(new),
                });
            }
        }
    }
    rows
}

/// The rows of rates, accelerations, power and mode where `now` and `next` values differ.
fn value_rows(now: &ProfileValues, next: &ProfileValues) -> Vec<Difference> {
    let rates = [
        (
            ReadField::RapidX,
            now.rapid_x_or_max(),
            next.rapid_x_or_max(),
        ),
        (
            ReadField::RapidY,
            now.rapid_y_or_max(),
            next.rapid_y_or_max(),
        ),
    ]
    .map(|(field, a, b)| (a != b).then_some((field, Amount::Rate(a), Amount::Rate(b))));
    let accelerations = [
        (
            ReadField::AccelerationX,
            now.acceleration_x_or_default(),
            next.acceleration_x_or_default(),
        ),
        (
            ReadField::AccelerationY,
            now.acceleration_y_or_default(),
            next.acceleration_y_or_default(),
        ),
    ]
    .map(|(field, a, b)| {
        (a != b).then_some((field, Amount::Acceleration(a), Amount::Acceleration(b)))
    });
    let power = (now.max_power != next.max_power).then_some((
        ReadField::MaxPower,
        Amount::Power(now.max_power),
        Amount::Power(next.max_power),
    ));
    let mode = (now.laser_mode != next.laser_mode).then_some((
        ReadField::LaserMode,
        Amount::Mode(now.laser_mode),
        Amount::Mode(next.laser_mode),
    ));
    rates
        .into_iter()
        .chain(accelerations)
        .chain([power, mode])
        .flatten()
        .map(|(field, curvyo, machine)| Difference {
            field,
            curvyo,
            machine,
        })
        .collect()
}

/// Where the profile differs from `read`: the fields `take_from_machine` would change, in the
/// order of the block (work area, travel, rates, accelerations, power, mode). Empty after a
/// take by construction.
#[must_use]
pub fn differences(profile: &MachineProfile, read: &ReadValues) -> Vec<Difference> {
    let mut taken = profile.clone();
    take_from_machine(&mut taken, read);
    let mut rows = area_rows(profile, &taken);
    rows.extend(value_rows(&profile.values, &taken.values));
    rows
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
        let out = take_from_machine(&mut p, &ortur());
        assert_eq!(out.taken.len(), 7);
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
        take_from_machine(&mut p, &ortur());
        let grbl11 = ReadValues {
            rapid_x: Some(6000.0),
            rapid_y: Some(6000.0),
            acceleration_x: Some(500.0),
            acceleration_y: Some(400.0),
            laser_mode: Some(true),
            s_max: Some(255),
            travel: Some([300.0, 200.0]),
        };
        take_from_machine(&mut p, &grbl11);
        assert_eq!(p.values.rapid_y, FeedRate::new(6000));
        assert_eq!(p.values.acceleration_x, Acceleration::new(500));
    }

    #[test]
    fn a_hand_edit_clears_its_mark_and_the_next_read_replaces_it() {
        let mut p = MachineProfile::generic_laser();
        take_from_machine(&mut p, &ortur());
        p.values.acceleration_y = Acceleration::new(1500);
        p.entered_by_hand(ReadField::AccelerationY);
        assert!(!p.read_from_machine.contains(&ReadField::AccelerationY));
        assert_eq!(p.read_from_machine.len(), 6);
        take_from_machine(&mut p, &ortur());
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
        take_from_machine(&mut p, &ortur());
        p.entered_by_hand(ReadField::MaxPower);
        assert!(p.entered_over_read.contains(&ReadField::MaxPower));
        take_from_machine(&mut p, &ortur());
        assert!(p.entered_over_read.is_empty());
        assert!(p.read_from_machine.contains(&ReadField::MaxPower));
    }

    #[test]
    fn absent_and_out_of_range_values_keep_field_and_mark() {
        let mut p = MachineProfile::generic_laser();
        take_from_machine(&mut p, &ortur());
        let before = p.clone();
        let out = take_from_machine(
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
        assert_eq!(p, before);
    }
}
