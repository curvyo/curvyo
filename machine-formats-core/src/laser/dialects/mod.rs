//! The laser dialect table: the one place that holds what each controller spells differently
//! (ADR zy8h; the CNC side's `gcode/dialects` is the model).

mod fluidnc;
mod grbl;
mod grblhal;
mod marlin;
mod smoothie;

/// The laser dialects the writer spells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialect {
    /// GRBL 1.1.
    Grbl,
    /// grblHAL.
    GrblHal,
    /// Smoothieware (power as a fraction, no beam words).
    Smoothie,
    /// `FluidNC` (speaks GRBL's words).
    FluidNc,
    /// Marlin with its laser feature (inline power words).
    Marlin,
}

/// The words that start, stop and toggle the beam.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerWords {
    /// A spindle word with `S` (`M3 S0`, `M4 S0`, `M5`).
    Spindle {
        /// Beam off.
        off: &'static str,
        /// Constant power mode.
        constant: &'static str,
        /// Dynamic power mode.
        dynamic: &'static str,
    },
    /// Marlin's inline mode: `S` rides the `G1`, a travel is dark by itself, no word around it.
    Inline {
        /// The word that clears the mode before the start.
        off: &'static str,
        /// Constant power mode.
        constant: &'static str,
        /// Dynamic power mode.
        dynamic: &'static str,
        /// The word that ends the job and returns to the standard mode.
        end: &'static str,
    },
    /// No beam word: `G1` fires at its `S`, `G0` is dark (Smoothieware's laser module).
    Motion,
}

impl PowerWords {
    /// The word that starts the job with the beam off.
    pub(crate) const fn start(self) -> Option<&'static str> {
        match self {
            Self::Spindle { off, .. } | Self::Inline { off, .. } => Some(off),
            Self::Motion => None,
        }
    }

    /// The mode word of the start (`M3 S0` is this word, then ` S0`).
    pub(crate) const fn mode(self, constant: bool) -> Option<&'static str> {
        match self {
            Self::Spindle {
                constant: c,
                dynamic: d,
                ..
            }
            | Self::Inline {
                constant: c,
                dynamic: d,
                ..
            } => Some(if constant { c } else { d }),
            Self::Motion => None,
        }
    }

    /// The word before a travel under constant power; only a spindle word has to be switched.
    pub(crate) const fn travel_off(self) -> Option<&'static str> {
        match self {
            Self::Spindle { off, .. } => Some(off),
            Self::Inline { .. } | Self::Motion => None,
        }
    }

    /// The word that ends the job.
    pub(crate) const fn end(self) -> Option<&'static str> {
        match self {
            Self::Spindle { off, .. } => Some(off),
            Self::Inline { end, .. } => Some(end),
            Self::Motion => None,
        }
    }

    /// Whether the beam is switched on before a burn under constant power (`M3 S<s>`).
    pub(crate) const fn switches_on_burn(self) -> bool {
        matches!(self, Self::Spindle { .. })
    }
}

/// How `S` is scaled from a power in tenths of a percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scale {
    /// `round(tenths * s_max / 1000)`, the maximum from the caller (`$30` or Max power).
    Controller,
    /// `round(tenths * max / 1000)` with a fixed maximum, whatever the caller says (Marlin's 0 to 255).
    Fixed(u16),
    /// `tenths / 1000` with three decimals (`S0.500`): a tenth of a percent is a per mille.
    Fraction,
}

impl Scale {
    /// The maximum the table states itself; `None` where the controller reports it.
    pub(crate) const fn stated_max(self) -> Option<u16> {
        match self {
            Self::Controller => None,
            Self::Fixed(max) => Some(max),
            Self::Fraction => Some(1),
        }
    }

    /// The maximum `{s_max}` fills to, given the caller's.
    pub(crate) const fn s_max(self, caller: u16) -> u16 {
        match self.stated_max() {
            Some(max) => max,
            None => caller,
        }
    }
}

/// What a dialect does with an analog air pump (`M67 E Q`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnalogAir {
    /// Writes no pump word; the job is otherwise unchanged (`laser-grbl`, accepted 2026-12-25).
    Drop,
    /// Writes the pump word.
    Write,
    /// The job is refused by name: the dialect has no analog output word (the new rows).
    Refuse,
}

/// The air assist words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AirWords {
    /// Air on.
    pub on: &'static str,
    /// Air off.
    pub off: &'static str,
}

/// One dialect's row: every word the writer needs that another dialect may spell otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LaserRules {
    /// The controller's name in a refusal ("Smoothieware has no air assist word yet").
    pub name: &'static str,
    /// The homing word of a job that homes; none where the job cannot home (the translation refuses it).
    pub home: Option<&'static str>,
    /// The millimetre word; none where the controller is in millimetres already.
    pub units: Option<&'static str>,
    /// The XY plane word; none where the controller has no plane words.
    pub plane: Option<&'static str>,
    /// The beam words.
    pub power: PowerWords,
    /// How `S` is scaled.
    pub scale: Scale,
    /// The air assist words; none where the controller has none (the translation refuses air).
    pub air: Option<AirWords>,
    /// Whether the controller reads `M62` to `M68` with pin numbers (S2-C4).
    pub pin_outputs: bool,
    /// Whether the controller's link reaches an add-on hook for a marker or a hook output (S2-C6).
    pub hooks: bool,
    /// What the dialect does with an analog air pump.
    pub analog_air: AnalogAir,
}

impl LaserRules {
    /// Whether the row has air assist words.
    pub(crate) const fn can_air(&self) -> bool {
        self.air.is_some()
    }

    /// Whether the row has a constant power mode (a row with no beam word is dynamic by itself).
    pub(crate) const fn can_constant(&self) -> bool {
        self.power.mode(true).is_some()
    }

    /// Whether the row can home from a job.
    pub(crate) const fn can_home(&self) -> bool {
        self.home.is_some()
    }

    /// Whether the row takes an output switch or a marker (pin words or a connector's hook).
    pub(crate) const fn takes_outputs(&self) -> bool {
        self.hooks || self.pin_outputs
    }

    /// Whether an analog air pump is refused by name.
    pub(crate) const fn refuses_analog_air(&self) -> bool {
        matches!(self.analog_air, AnalogAir::Refuse)
    }
}

impl Dialect {
    /// Every dialect.
    pub const ALL: [Self; 5] = [
        Self::Grbl,
        Self::GrblHal,
        Self::Smoothie,
        Self::FluidNc,
        Self::Marlin,
    ];

    /// The row of this dialect.
    pub(crate) const fn row(self) -> &'static LaserRules {
        match self {
            Self::Grbl => &grbl::ROW,
            Self::GrblHal => &grblhal::ROW,
            Self::Smoothie => &smoothie::ROW,
            Self::FluidNc => &fluidnc::ROW,
            Self::Marlin => &marlin::ROW,
        }
    }

    /// Whether the controller reads `M62` to `M68` with pin numbers: grblHAL only (S2-C4).
    #[must_use]
    pub const fn pin_outputs(self) -> bool {
        self.row().pin_outputs
    }

    /// Whether `S` is scaled to a maximum the controller reports (GRBL's `$30`): the rows whose
    /// connector must ask for it. Smoothieware's fraction and Marlin's 0 to 255 need no report.
    #[must_use]
    pub const fn scales_to_controller(self) -> bool {
        matches!(self.row().scale, Scale::Controller)
    }

    /// The controller's name as a refusal says it ("Smoothieware").
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.row().name
    }

    /// Whether the dialect reaches a connector add-on by the marker hook (the `hooks` column).
    #[must_use]
    pub const fn takes_hook(self) -> bool {
        self.row().hooks
    }

    /// Whether the dialect drops an analog air pump's word and writes the rest of the job (`analog_air` column: `laser-grbl`).
    #[must_use]
    pub const fn drops_analog_air(self) -> bool {
        matches!(self.row().analog_air, AnalogAir::Drop)
    }

    /// The maximum `S` the table states itself (Smoothieware 1, Marlin 255); `None` where the
    /// controller reports it (`$30`).
    #[must_use]
    pub const fn stated_max(self) -> Option<u16> {
        self.row().scale.stated_max()
    }

    /// The key that names this dialect's writer.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::Grbl => "laser-grbl",
            Self::GrblHal => "laser-grblhal",
            Self::Smoothie => "laser-smoothie",
            Self::FluidNc => "laser-fluidnc",
            Self::Marlin => "laser-marlin",
        }
    }

    /// The dialect a key names; `None` for a key this crate's writers do not know.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|dialect| dialect.key() == key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grbl_row() {
        let row = Dialect::Grbl.row();
        assert_eq!(row.name, "GRBL");
        assert!(row.hooks);
        assert_eq!(
            (row.home, row.units, row.plane),
            (Some("$H"), Some("G21"), Some("G17"))
        );
        assert_eq!(
            row.power,
            PowerWords::Spindle {
                off: "M5",
                constant: "M3",
                dynamic: "M4"
            }
        );
        assert_eq!(row.scale, Scale::Controller);
        assert_eq!(
            row.air,
            Some(AirWords {
                on: "M8",
                off: "M9"
            })
        );
        assert!(!row.pin_outputs);
        assert_eq!(row.analog_air, AnalogAir::Drop);
    }

    #[test]
    fn grblhal_row_differs_from_grbl_in_pins_and_analog_air_only() {
        let (grbl, hal) = (*Dialect::Grbl.row(), *Dialect::GrblHal.row());
        assert!(hal.pin_outputs);
        assert_eq!(hal.analog_air, AnalogAir::Write);
        assert_eq!(
            LaserRules {
                name: "grblHAL",
                pin_outputs: true,
                analog_air: AnalogAir::Write,
                ..grbl
            },
            hal
        );
    }

    #[test]
    fn only_the_grbl_rows_scale_to_the_controllers_maximum() {
        let scaled: Vec<_> = Dialect::ALL
            .into_iter()
            .filter(|d| d.scales_to_controller())
            .collect();
        assert_eq!(scaled, [Dialect::Grbl, Dialect::GrblHal, Dialect::FluidNc]);
    }

    #[test]
    fn keys_round_trip() {
        for dialect in Dialect::ALL {
            assert_eq!(Dialect::parse(dialect.key()), Some(dialect));
        }
        assert_eq!(Dialect::parse("laser-nope"), None);
    }
}
