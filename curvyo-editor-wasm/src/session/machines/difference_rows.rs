//! The rows of the Differs from machine block: each difference as the texts the maker reads.

use curvyo_cnc_core::machine_read::{Amount as CncAmount, Axis, CncField};
use curvyo_document_core::DocumentSize;
use curvyo_laser_core::{Amount as LaserAmount, ReadField};

/// One row of the block: the field, its name and the text the maker reads.
pub(super) struct Row {
    pub(super) key: &'static str,
    pub(super) name: String,
    /// "Curvyo's value → the machine's value" with the unit once.
    pub(super) text: String,
    /// What a screen reader says after the name (the arrow is never read).
    pub(super) spoken: String,
}

/// A number in mm with up to three decimals and no trailing zeros.
fn mm(value: f64) -> String {
    super::number((value * 1000.0).round() / 1000.0)
}

/// A whole number with thousands commas.
fn whole(value: f64) -> String {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    // a rounded, non-negative rate
    curvyo_laser_core::grouped(value.round().max(0.0) as u64)
}

/// A row's two numbers: the text of each side and the unit once.
struct Sides {
    curvyo: String,
    machine: String,
    unit: &'static str,
}

impl Sides {
    fn row(self, key: &'static str, name: &str) -> Row {
        let unit = if self.unit.is_empty() {
            String::new()
        } else {
            format!(" {}", self.unit)
        };
        Row {
            key,
            name: name.to_owned(),
            text: format!("{} → {}{unit}", self.curvyo, self.machine),
            spoken: format!(
                "Curvyo {}{unit}, machine {}{unit}",
                self.curvyo, self.machine
            ),
        }
    }
}

fn size_text(size: DocumentSize) -> String {
    format!("{} × {}", mm(size.width.as_mm()), mm(size.height.as_mm()))
}

pub(super) fn laser_rows(rows: &[curvyo_laser_core::Difference]) -> Vec<Row> {
    rows.iter()
        .filter_map(|d| {
            let (key, name) = match d.field {
                ReadField::WorkArea => ("work_area", "Work area"),
                ReadField::TravelX => ("travel_x", "X travel"),
                ReadField::TravelY => ("travel_y", "Y travel"),
                ReadField::RapidX => ("rapid_x", "Rapid X"),
                ReadField::RapidY => ("rapid_y", "Rapid Y"),
                ReadField::AccelerationX => ("acceleration_x", "Acceleration X"),
                ReadField::AccelerationY => ("acceleration_y", "Acceleration Y"),
                ReadField::MaxPower => ("max_power", "Max power"),
                ReadField::LaserMode => ("laser_mode", "Laser mode"),
            };
            let sides = match (d.curvyo, d.machine) {
                (LaserAmount::Size(a), LaserAmount::Size(b)) => Sides {
                    curvyo: size_text(a),
                    machine: size_text(b),
                    unit: "mm",
                },
                (LaserAmount::Length(a), LaserAmount::Length(b)) => Sides {
                    curvyo: mm(a.as_mm()),
                    machine: mm(b.as_mm()),
                    unit: "mm",
                },
                (LaserAmount::Rate(a), LaserAmount::Rate(b)) => Sides {
                    curvyo: whole(a.get().into()),
                    machine: whole(b.get().into()),
                    unit: "mm/min",
                },
                (LaserAmount::Acceleration(a), LaserAmount::Acceleration(b)) => Sides {
                    curvyo: whole(a.get().into()),
                    machine: whole(b.get().into()),
                    unit: "mm/s²",
                },
                (LaserAmount::Power(a), LaserAmount::Power(b)) => Sides {
                    curvyo: whole(f64::from(a.get())),
                    machine: whole(f64::from(b.get())),
                    unit: "",
                },
                (LaserAmount::Mode(a), LaserAmount::Mode(b)) => {
                    let word = |on: bool| if on { "On" } else { "Off" }.to_owned();
                    Sides {
                        curvyo: word(a),
                        machine: word(b),
                        unit: "",
                    }
                }
                _ => return None,
            };
            Some(sides.row(key, name))
        })
        .collect()
}

pub(super) fn cnc_rows(rows: &[curvyo_cnc_core::machine_read::Difference]) -> Vec<Row> {
    rows.iter()
        .filter_map(|d| {
            let (key, name) = match d.field {
                CncField::WorkArea => ("work_area", "Work area".to_owned()),
                CncField::TravelX => ("travel_x", "X travel".to_owned()),
                CncField::TravelY => ("travel_y", "Y travel".to_owned()),
                CncField::TravelZ => ("travel_z", "Z travel".to_owned()),
                CncField::SafeHeight => ("safe_height", "Safe height".to_owned()),
                CncField::ChangeHeight => ("change_height", "Change height".to_owned()),
                CncField::Rate(a) => (
                    match a {
                        Axis::X => "x_rate",
                        Axis::Y => "y_rate",
                        Axis::Z => "z_rate",
                    },
                    format!("{} max rate", a.letter()),
                ),
                CncField::Acceleration(a) => (
                    match a {
                        Axis::X => "x_acceleration",
                        Axis::Y => "y_acceleration",
                        Axis::Z => "z_acceleration",
                    },
                    format!("{} acceleration", a.letter()),
                ),
                CncField::SpindleMax => ("spindle_max", "Spindle max".to_owned()),
            };
            let sides = match (d.curvyo, d.machine) {
                (CncAmount::Size(a), CncAmount::Size(b)) => Sides {
                    curvyo: size_text(a),
                    machine: size_text(b),
                    unit: "mm",
                },
                (CncAmount::Length(a), CncAmount::Length(b)) => Sides {
                    curvyo: mm(a.as_mm()),
                    machine: mm(b.as_mm()),
                    unit: "mm",
                },
                (CncAmount::Rate(a), CncAmount::Rate(b)) => Sides {
                    curvyo: whole(a.get()),
                    machine: whole(b.get()),
                    unit: "mm/min",
                },
                (CncAmount::Acceleration(a), CncAmount::Acceleration(b)) => Sides {
                    curvyo: whole(a.get()),
                    machine: whole(b.get()),
                    unit: "mm/s²",
                },
                (CncAmount::Spindle(a), CncAmount::Spindle(b)) => Sides {
                    curvyo: whole(a.get().into()),
                    machine: whole(b.get().into()),
                    unit: "rpm",
                },
                _ => return None,
            };
            Some(sides.row(key, &name))
        })
        .collect()
}
