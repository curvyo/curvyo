//! Takes the controller's reported settings into a CNC profile's values and says what a take
//! would change (`specs/cac8`): the work area from the travel, Z travel, rates, accelerations and
//! the spindle maximum. Pure; nothing here can write a `$` setting.

use curvyo_document_core::{DocumentSize, Length, area_after, lengths_apart, sizes_apart};

use crate::profile::{CncValues, WORK_AREA_MM, Z_TRAVEL_MM};
use crate::units::{AccelMmS2, FeedMmMin, Rpm};

/// What the controller reported, in the units of the profile; `None` for what it did not report
/// or what no value of the profile can hold.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CncRead {
    /// `$110` to `$112`, whole mm/min.
    pub rapid: [Option<FeedMmMin>; 3],
    /// `$120` to `$122`, whole mm/s².
    pub acceleration: [Option<AccelMmS2>; 3],
    /// `$30`, the spindle's highest speed.
    pub s_max: Option<Rpm>,
    /// `$130` and `$131`.
    pub travel: Option<[Length; 2]>,
    /// `$132`.
    pub travel_z: Option<Length>,
}

/// An axis of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// X.
    X,
    /// Y.
    Y,
    /// Z.
    Z,
}

impl Axis {
    /// The axes in the order of the controller's settings.
    pub const ALL: [Self; 3] = [Self::X, Self::Y, Self::Z];

    /// The place of the axis in a per-axis array: 0, 1 or 2.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
            Self::Z => 2,
        }
    }

    /// The axis letter.
    #[must_use]
    pub const fn letter(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
        }
    }
}

/// A field a take can set or a difference can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CncField {
    /// The work area (`$130`, `$131`).
    WorkArea,
    /// The travel of X last taken (`$130`).
    TravelX,
    /// The travel of Y last taken (`$131`).
    TravelY,
    /// The Z travel (`$132`).
    TravelZ,
    /// The safe height, lowered with a smaller Z travel.
    SafeHeight,
    /// The tool change height, lowered with a smaller Z travel.
    ChangeHeight,
    /// The maximum rate of an axis (`$110` to `$112`).
    Rate(Axis),
    /// The acceleration of an axis (`$120` to `$122`).
    Acceleration(Axis),
    /// The spindle maximum (`$30`).
    SpindleMax,
}

/// A value of a difference row, in the unit its field has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Amount {
    /// The work area.
    Size(DocumentSize),
    /// A travel.
    Length(Length),
    /// A rate in mm/min.
    Rate(FeedMmMin),
    /// An acceleration in mm/s².
    Acceleration(AccelMmS2),
    /// A spindle speed.
    Spindle(Rpm),
}

/// One field where Curvyo's machine differs from the controller: what a take would change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Difference {
    /// The field.
    pub field: CncField,
    /// What the profile holds now.
    pub curvyo: Amount,
    /// What the take would write.
    pub machine: Amount,
}

/// The travel when both sides are a usable work-area side of a mill.
fn usable_travel(read: &CncRead) -> Option<DocumentSize> {
    let [w, h] = read.travel?;
    let side = |l: Length| {
        let mm = l.as_mm();
        mm.is_finite() && (WORK_AREA_MM.0..=WORK_AREA_MM.1).contains(&mm)
    };
    (side(w) && side(h)).then(|| DocumentSize::new(w, h))
}

/// The Z travel `read` reports when it is usable and more than 0.01 mm from `now`.
fn z_after(now: Length, read: &CncRead) -> Option<Length> {
    let z = read.travel_z?;
    let mm = z.as_mm();
    let usable = mm.is_finite() && (Z_TRAVEL_MM.0..=Z_TRAVEL_MM.1).contains(&mm);
    (usable && lengths_apart(z, now)).then_some(z)
}

/// Takes `read` into `values`, remembering the travel in `taken`: every reported value in its
/// range is set, anything else is left alone. The work area follows the travel unless the maker
/// made it smaller on purpose. A lower Z travel pulls the safe and change heights down with it,
/// and a spindle maximum below the minimum is skipped, so the values stay valid.
pub fn take_from_machine(values: &mut CncValues, taken: &mut Option<DocumentSize>, read: &CncRead) {
    if let Some(travel) = usable_travel(read) {
        values.work_area = area_after(values.work_area, *taken, travel).0;
        *taken = Some(travel);
    }
    if let Some(z) = z_after(values.z_travel, read) {
        values.z_travel = z;
        if values.safe_height.as_mm() > z.as_mm() {
            values.safe_height = z;
        }
        values.change = values.change.clamped(values.safe_height, values.z_travel);
    }
    for (slot, reported) in values.max_rate.iter_mut().zip(read.rapid) {
        if let Some(rate) = reported {
            *slot = rate;
        }
    }
    for (slot, reported) in values.acceleration.iter_mut().zip(read.acceleration) {
        if let Some(acceleration) = reported {
            *slot = acceleration;
        }
    }
    let spindle = read
        .s_max
        .filter(|max| max.get() >= 1 && *max >= values.spindle_min);
    if let Some(max) = spindle {
        values.spindle_max = max;
    }
}

/// A length row when `old` and `new` are more than 0.01 mm apart.
fn length_row(field: CncField, old: Length, new: Length) -> Option<Difference> {
    lengths_apart(old, new).then_some(Difference {
        field,
        curvyo: Amount::Length(old),
        machine: Amount::Length(new),
    })
}

/// The rows of the work area, the travel last taken, Z travel and the heights it pulls down.
fn length_rows(
    (values, taken): (&CncValues, Option<DocumentSize>),
    (next, next_taken): (&CncValues, Option<DocumentSize>),
) -> Vec<Difference> {
    let mut rows = Vec::new();
    if sizes_apart(values.work_area, next.work_area) {
        rows.push(Difference {
            field: CncField::WorkArea,
            curvyo: Amount::Size(values.work_area),
            machine: Amount::Size(next.work_area),
        });
    }
    if let (Some(before), Some(after)) = (taken, next_taken) {
        rows.extend(length_row(CncField::TravelX, before.width, after.width));
        rows.extend(length_row(CncField::TravelY, before.height, after.height));
    }
    rows.extend(length_row(
        CncField::TravelZ,
        values.z_travel,
        next.z_travel,
    ));
    rows.extend(length_row(
        CncField::SafeHeight,
        values.safe_height,
        next.safe_height,
    ));
    rows.extend(length_row(
        CncField::ChangeHeight,
        values.change.change_height,
        next.change.change_height,
    ));
    rows
}

/// The rows of rates, accelerations and the spindle maximum.
fn value_rows(values: &CncValues, next: &CncValues) -> Vec<Difference> {
    let mut rows = Vec::new();
    for axis in Axis::ALL {
        let i = axis.index();
        if values.max_rate[i] != next.max_rate[i] {
            rows.push(Difference {
                field: CncField::Rate(axis),
                curvyo: Amount::Rate(values.max_rate[i]),
                machine: Amount::Rate(next.max_rate[i]),
            });
        }
    }
    for axis in Axis::ALL {
        let i = axis.index();
        if values.acceleration[i] != next.acceleration[i] {
            rows.push(Difference {
                field: CncField::Acceleration(axis),
                curvyo: Amount::Acceleration(values.acceleration[i]),
                machine: Amount::Acceleration(next.acceleration[i]),
            });
        }
    }
    if values.spindle_max != next.spindle_max {
        rows.push(Difference {
            field: CncField::SpindleMax,
            curvyo: Amount::Spindle(values.spindle_max),
            machine: Amount::Spindle(next.spindle_max),
        });
    }
    rows
}

/// Where the values differ from `read`: the fields `take_from_machine` would change, in the order
/// of the block. Empty after a take by construction.
#[must_use]
pub fn differences(
    values: &CncValues,
    taken: Option<DocumentSize>,
    read: &CncRead,
) -> Vec<Difference> {
    let (mut next, mut next_taken) = (values.clone(), taken);
    take_from_machine(&mut next, &mut next_taken, read);
    let mut rows = length_rows((values, taken), (&next, next_taken));
    rows.extend(value_rows(values, &next));
    rows
}
