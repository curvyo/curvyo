//! The types of what each dialect writes differently (`specs/0161-cnc-output` criteria 85 to
//! 87, `adrs.md` CN33); the values are in each dialect's file. The codes are each controller's
//! own, from the documentation recorded in `plan.md` (slice 7).

/// How a tool change is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChangeStyle {
    /// A manual change: a pause with its comment (criterion 75). `stop` is the controller's pause
    /// word; `probe` whether its probe words (`G38.2`, `G10 L20`) are the same as GRBL's, else
    /// the probe steps and their clip pauses are left out whatever the profile stores.
    ManualPause {
        /// The word that pauses the job.
        stop: &'static str,
        /// Whether the controller reads GRBL's probe words.
        probe: bool,
    },
    /// `T<n> M6` and then the tool length offset (criterion 86).
    M6(LengthOffset),
}

/// The tool length offset after `T<n> M6`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LengthOffset {
    /// None: the controller's tool change handles it (grblHAL).
    None,
    /// `G43`: the loaded tool's (`LinuxCNC`).
    Loaded,
    /// `G43 H<n>` (Mach3, Mach4).
    Numbered,
}

/// How a Drill is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrillStyle {
    /// Rapids and plunges (criterion 38).
    Plain,
    /// `G98` with `G81` or `G83` (criterion 87).
    Canned,
}

/// How the dwell's `P` is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DwellUnit {
    /// Seconds.
    Seconds,
    /// Seconds with a decimal point: Mach reads a `P` without one as milliseconds.
    SecondsWithPoint,
    /// Whole milliseconds in `P` (Duet, Masso, UCCNC).
    Milliseconds,
    /// `S` in whole seconds, rounded up: Smoothie reads `P` as seconds or milliseconds by its mode.
    SecondsWord,
}

/// How a comment line is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    /// `(text)`.
    Parens,
    /// `;text` to the end of the line.
    Semicolon,
}

/// How an arc move is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArcWords {
    /// `G2` and `G3` with incremental `I J` and the Z word of a helix: GRBL, GRBL M3, GRBL-STM,
    /// grblHAL and `LinuxCNC`, each with the quote recorded in `specs/bn46-*/plan.md`.
    Helical,
    /// `G2` and `G3` with incremental `I J` at constant Z; an arc that changes Z is cut into
    /// `G1` chords.
    FlatArcs,
    /// `G1` lines along the arc within the toolpath's flattening tolerance.
    Chords,
}

/// Which optional spindle words a dialect has (`specs/bkdk-canonical-machine-interface` S1-C13):
/// a canonical block with a word the dialect lacks is refused, never dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Words {
    /// `M4`, the spindle counter-clockwise.
    pub reverse: bool,
    /// `M7`, `M8` and `M9`.
    pub coolant: bool,
    /// `M62` to `M68` with the controller's own pin numbers (grblHAL only).
    pub pin_outputs: bool,
}

impl Words {
    /// Every word a dialect other than grblHAL has; the pin words are grblHAL's alone.
    pub const ALL: Self = Self {
        reverse: true,
        coolant: true,
        pin_outputs: false,
    };
}

/// One dialect's rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rules {
    /// The lines after the header, before the first tool.
    pub preamble: &'static [&'static str],
    /// The tool change.
    pub change: ChangeStyle,
    /// The Drill.
    pub drill: DrillStyle,
    /// The dwell.
    pub dwell: DwellUnit,
    /// A header line the dialect adds.
    pub note: Option<&'static str>,
    /// The comment style.
    pub comment: CommentStyle,
    /// The lines after `G0 Z<safe>`, the program's end (empty: the file's end ends it).
    pub end: &'static [&'static str],
    /// How arcs are written.
    pub arcs: ArcWords,
    /// Which optional spindle words the dialect has.
    pub words: Words,
}

/// The modal reset after the units line: no cutter compensation, no tool length offset, no
/// canned cycle.
pub(crate) const RESET: &str = "G40 G49 G80";
/// The units, distance, plane and feed mode of every dialect.
pub(crate) const UNITS: &str = "G21 G90 G17 G94";

impl Rules {
    /// The word of a pause in the job: the controller's own pause word, `M0` where it has an `M6`.
    pub const fn pause(&self) -> &'static str {
        match self.change {
            ChangeStyle::ManualPause { stop, .. } => stop,
            ChangeStyle::M6(_) => "M0",
        }
    }

    /// `G4` for `seconds` in the dialect's unit.
    pub fn dwell_line(&self, seconds: f64) -> String {
        use super::text::number;
        use super::writer::whole;
        match self.dwell {
            DwellUnit::Seconds => format!("G4 P{}", number(seconds)),
            DwellUnit::SecondsWithPoint => {
                let p = number(seconds);
                let point = if p.contains('.') { "" } else { ".0" };
                format!("G4 P{p}{point}")
            }
            DwellUnit::Milliseconds => format!("G4 P{}", whole(seconds * 1000.0)),
            DwellUnit::SecondsWord => format!("G4 S{}", whole(seconds.ceil())),
        }
    }
}
