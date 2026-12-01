//! The cutter machine profile body (`specs/0159-cutting-plotter` criteria 2, 67, 69, 74, `adrs.md`
//! PL1, PL26): work areas, origin corner, output format, force range, default numbers, carriages,
//! GPGL step and connection.

use curvyo_document_core::DocumentSize;
use curvyo_library_core::{Connection, MIN_SIDE_MM, NamedArea, WorkArea, areas_valid};

pub use crate::cutcutgo::CutcutgoSettings;
use crate::numbers::{PressurePct, SpeedMmS};
use crate::picks::Carriage;
use crate::tools::Tool;

/// The longest profile name.
pub const MAX_NAME_CHARS: usize = 60;

/// What Export job file writes for a profile (criterion 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutputFormat {
    /// An SVG at mat scale for Cricut Design Space (criterion 11).
    DesignSpaceSvg,
    /// HPGL for an open plotter (criterion 13).
    Hpgl,
    /// Graphtec's GP-GL for Silhouette and Graphtec cutters (criterion 70).
    Gpgl,
    /// ASCII DXF R12 for the Brother `ScanNCut` (criterion 78).
    Dxf,
    /// G-code for an original Cricut Maker running `CutcutGo` (criterion 86).
    CutcutGo,
}

impl OutputFormat {
    /// Every format.
    pub const ALL: [Self; 5] = [
        Self::DesignSpaceSvg,
        Self::Hpgl,
        Self::Gpgl,
        Self::Dxf,
        Self::CutcutGo,
    ];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::DesignSpaceSvg => "design_space_svg",
            Self::Hpgl => "hpgl",
            Self::Gpgl => "gpgl",
            Self::Dxf => "dxf",
            Self::CutcutGo => "cutcutgo",
        }
    }

    /// The format a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.key() == key)
    }

    /// The name the Output row and the save dialog show.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::DesignSpaceSvg => "Design Space SVG",
            Self::Hpgl => "HPGL",
            Self::Gpgl => "GPGL",
            Self::Dxf => "DXF",
            Self::CutcutGo => "CutcutGo",
        }
    }

    /// The file extension, without the dot.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::DesignSpaceSvg => "svg",
            Self::Hpgl => "plt",
            Self::Gpgl => "gpgl",
            Self::Dxf => "dxf",
            Self::CutcutGo => "nc",
        }
    }

    /// The file's media type.
    #[must_use]
    pub const fn media_type(self) -> &'static str {
        match self {
            Self::DesignSpaceSvg => "image/svg+xml",
            Self::Hpgl => "application/vnd.hp-hpgl",
            Self::Gpgl => "application/octet-stream",
            Self::Dxf => "image/vnd.dxf",
            Self::CutcutGo => "text/plain",
        }
    }

    /// Whether the machine sets pressure and speed itself, so the numbers are hidden (UX C13):
    /// Design Space and the `ScanNCut`'s DXF (criterion 77).
    #[must_use]
    pub const fn sets_numbers(self) -> bool {
        matches!(self, Self::DesignSpaceSvg | Self::Dxf)
    }

    /// Whether the machine is a Cricut in Design Space, with its Tools list, clamps and blade
    /// picks (criteria 45, 51).
    #[must_use]
    pub const fn is_design_space(self) -> bool {
        matches!(self, Self::DesignSpaceSvg)
    }

    /// Whether the file carries Pressure: not where the machine sets the numbers, and not on
    /// `CutcutGo`, which has no force command (criterion 85, `ux-notes.md` C39).
    #[must_use]
    pub const fn writes_pressure(self) -> bool {
        !self.sets_numbers() && !matches!(self, Self::CutcutGo)
    }

    /// Whether the machine holds its tools in the Cricut clamps A and B (criteria 51, 85): Design
    /// Space and `CutcutGo`.
    #[must_use]
    pub const fn has_clamps(self) -> bool {
        matches!(self, Self::DesignSpaceSvg | Self::CutcutGo)
    }

    /// Whether a page of this format has materials: every format but DXF, whose machine sets
    /// everything itself (criterion 77, `ux-notes.md` C37).
    #[must_use]
    pub const fn has_materials(self) -> bool {
        !matches!(self, Self::Dxf)
    }

    /// Line 3 of a row whose numbers the machine sets (criterion 77, `ux-notes.md` C38).
    #[must_use]
    pub const fn set_text(self) -> &'static str {
        match self {
            Self::Dxf => "Set on the ScanNCut",
            _ => "Set in Design Space",
        }
    }
}

/// The corner of the work area the machine counts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OriginCorner {
    /// Top left, Y down.
    TopLeft,
    /// Bottom left, Y up (the HPGL default).
    BottomLeft,
}

impl OriginCorner {
    /// Every corner.
    pub const ALL: [Self; 2] = [Self::TopLeft, Self::BottomLeft];

    /// The stored spelling.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::TopLeft => "top_left",
            Self::BottomLeft => "bottom_left",
        }
    }

    /// The corner a stored spelling names.
    #[must_use]
    pub fn parse(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|corner| corner.key() == key)
    }
}

/// The plotter's force range that Pressure maps onto (criterion 13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ForceRange {
    min: u16,
    max: u16,
}

impl ForceRange {
    /// The highest force any profile may name.
    pub const LIMIT: u16 = 1_000;

    /// `min` to `max` when `1 <= min <= max <= LIMIT`.
    #[must_use]
    pub fn new(min: u64, max: u64) -> Option<Self> {
        let min = u16::try_from(min).ok()?;
        let max = u16::try_from(max).ok()?;
        (1 <= min && min <= max && max <= Self::LIMIT).then_some(Self { min, max })
    }

    /// The lowest force.
    #[must_use]
    pub const fn min(self) -> u16 {
        self.min
    }

    /// The highest force.
    #[must_use]
    pub const fn max(self) -> u16 {
        self.max
    }

    /// `pressure` mapped linearly from 1 to 100 % onto the range, rounded half up to a whole
    /// force (criterion 13; Proposal: 1 % is the lowest force, 100 % the highest).
    #[must_use]
    pub fn force_of(self, pressure: PressurePct) -> u16 {
        let span = u32::from(self.max - self.min);
        let step = u32::from(pressure.get() - 1);
        let scaled = (span * step * 2 + 99) / (99 * 2);
        // invariant: scaled <= span <= u16::MAX
        self.min + u16::try_from(scaled).unwrap_or(u16::MAX - self.min)
    }
}

/// The GP-GL numbers of a machine (criterion 74, `adrs.md` PL26 finding 1): its plotter step and
/// how many speed levels `!` takes. Set by each built-in and kept by a copy; no field shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GpglSettings {
    step_um: u16,
    speed_levels: u8,
}

impl GpglSettings {
    /// The Silhouette's: a fixed step of 0.05 mm and the levels 1 to 10 of `!` (the Silhouette
    /// protocol notes of `fablabnbg/inkscape-silhouette`, `plan.md` P6 sources).
    pub const SILHOUETTE: Self = Self {
        step_um: 50,
        speed_levels: 10,
    };
    /// The Graphtec's: the GP-GL step menu's factory setting of 0.1 mm and the levels 1 to 10 of
    /// `!` (Graphtec's GP-GL reference; `plan.md` P6 sources).
    pub const GRAPHTEC: Self = Self {
        step_um: 100,
        speed_levels: 10,
    };
    /// The steps the GP-GL step menu offers: 0.01, 0.025, 0.05 and 0.1 mm.
    pub const STEPS_UM: [u16; 4] = [10, 25, 50, 100];

    /// The settings when `step_um` is a step of the menu and `speed_levels` 1 to 100.
    #[must_use]
    pub fn new(step_um: u64, speed_levels: u64) -> Option<Self> {
        let step_um = u16::try_from(step_um).ok()?;
        let speed_levels = u8::try_from(speed_levels).ok()?;
        (Self::STEPS_UM.contains(&step_um) && (1..=100).contains(&speed_levels)).then_some(Self {
            step_um,
            speed_levels,
        })
    }

    /// The plotter step in µm.
    #[must_use]
    pub const fn step_um(self) -> u16 {
        self.step_um
    }

    /// The save dialog's file type: "Silhouette GPGL" at the Silhouette's fixed 0.05 mm step,
    /// "Graphtec GPGL" at another (`ux-notes.md` 22.3; Proposal: a copy keeps its machine's word).
    #[must_use]
    pub const fn file_type(self) -> &'static str {
        if self.step_um == Self::SILHOUETTE.step_um {
            "Silhouette GPGL"
        } else {
            "Graphtec GPGL"
        }
    }

    /// The number of speed levels.
    #[must_use]
    pub const fn speed_levels(self) -> u8 {
        self.speed_levels
    }

    /// `speed` as a level of `!`: its share of `max`, rounded half up, held to 1 to the levels
    /// (criterion 70; level n runs at `max` x n / levels).
    #[must_use]
    pub fn speed_level(self, speed: SpeedMmS, max: SpeedMmS) -> u8 {
        let levels = u64::from(self.speed_levels);
        let max = u64::from(max.get().max(1));
        let level = (u64::from(speed.get()) * levels * 2 + max) / (max * 2);
        // invariant: clamped to 1..=levels <= 100
        u8::try_from(level.clamp(1, levels)).unwrap_or(self.speed_levels)
    }
}

/// The values of a cutter profile and of its copy on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutterValues {
    /// The profile's name.
    pub name: String,
    /// The named work areas the machine offers, the first the default (lead decision
    /// 2026-11-28); a page is one of them.
    pub work_areas: Vec<NamedArea>,
    /// The corner the machine counts from.
    pub origin: OriginCorner,
    /// What Export job file writes.
    pub output_format: OutputFormat,
    /// The force range Pressure maps onto.
    pub force: ForceRange,
    /// The highest speed.
    pub max_speed: SpeedMmS,
    /// A new operation's Pressure.
    pub default_pressure: PressurePct,
    /// A new operation's Speed, at most `max_speed`.
    pub default_speed: SpeedMmS,
    /// How the profile reaches its machine (sending is slice 6).
    pub connection: Connection,
    /// The tools the machine has on, in criterion 45's order, each once; kept on HPGL, where none
    /// is offered (`adrs.md` PL17).
    pub tools: Vec<Tool>,
    /// The tool carriages of a GPGL machine, 1 or 2 (criterion 69); 1 on the others.
    pub carriages: u8,
    /// The GP-GL step and speed levels (criterion 74); kept, unused, on the other formats.
    pub gpgl: GpglSettings,
    /// The Z and margin fields of a `CutcutGo` machine (criterion 84); kept, unused, on the other
    /// formats.
    pub cutcutgo: CutcutgoSettings,
    /// The carriage a Cut defaults to on a two-carriage page (criterion 69): Tool 2 on the Cameo
    /// 5, whose Tool 1 holds only 300 gf, else Tool 1 (lead decision 2026-12-01, Proposal). Not
    /// stored: a page copy of a built-in takes its built-in's, an own machine Tool 1.
    pub cut_carriage: Carriage,
}

impl CutterValues {
    /// Whether the values hold together: a name of 1 to 60 characters, the default speed within
    /// the max speed, 1 to 16 named work areas and the connection valid.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        let chars = self.name.trim().chars().count();
        (1..=MAX_NAME_CHARS).contains(&chars)
            && self.default_speed <= self.max_speed
            && areas_valid(&self.work_areas)
            && self.connection.is_valid()
            && self.tools.windows(2).all(|w| w[0] < w[1])
            && (1..=2).contains(&self.carriages)
    }

    /// Whether operations pick a carriage: a GPGL machine with two (criterion 69).
    #[must_use]
    pub fn two_carriages(&self) -> bool {
        self.output_format == OutputFormat::Gpgl && self.carriages == 2
    }

    /// The work area at `index`, the first for an index past the list.
    #[must_use]
    pub fn work_area(&self, index: usize) -> Option<&NamedArea> {
        self.work_areas
            .get(index)
            .or_else(|| self.work_areas.first())
    }

    /// The page size of a page on the work area at `index` (the first past the list).
    #[must_use]
    pub fn page_size_of(&self, index: usize) -> DocumentSize {
        self.work_area(index).map_or_else(
            || DocumentSize::from_mm(MIN_SIDE_MM, MIN_SIDE_MM),
            |a| area_size(a.area),
        )
    }

    /// The page size of a new page that takes these values: the first work area.
    #[must_use]
    pub fn page_size(&self) -> DocumentSize {
        self.page_size_of(0)
    }
}

/// The page size of `area`.
fn area_size(area: WorkArea) -> DocumentSize {
    DocumentSize::from_mm(area.width_mm(), area.height_mm())
}

/// A cutter profile record: its id, when it was last changed and its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutterProfile {
    /// The record id (a UUID, or a built-in's id).
    pub id: String,
    /// Milliseconds since the Unix epoch of the last change.
    pub modified: i64,
    /// The values.
    pub values: CutterValues,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_maps_linearly_onto_the_force_range() {
        let range = ForceRange::new(1, 80).unwrap();
        let force = |p| range.force_of(PressurePct::new(p).unwrap());
        assert_eq!(force(1), 1);
        assert_eq!(force(100), 80);
        assert_eq!(force(40), 32, "1 + 39 * 79 / 99 = 32.12");
        assert_eq!(force(50), 40, "1 + 49 * 79 / 99 = 40.10");
        assert!(ForceRange::new(0, 10).is_none());
        assert!(ForceRange::new(10, 9).is_none());
    }

    #[test]
    fn the_output_formats_have_their_spellings_and_files() {
        assert_eq!(OutputFormat::parse("hpgl"), Some(OutputFormat::Hpgl));
        assert_eq!(OutputFormat::DesignSpaceSvg.extension(), "svg");
        assert_eq!(OutputFormat::Hpgl.label(), "HPGL");
        assert!(OutputFormat::DesignSpaceSvg.sets_numbers());
        assert_eq!(OutputFormat::parse("gpgl"), Some(OutputFormat::Gpgl));
        assert_eq!(OutputFormat::Gpgl.extension(), "gpgl");
        assert!(!OutputFormat::Gpgl.sets_numbers(), "criterion 68");
    }

    /// Criterion 70: Speed maps onto the levels of `!`, rounded and held to 1 to the levels.
    #[test]
    fn speed_maps_onto_the_gpgl_levels() {
        let level = |s, max| {
            GpglSettings::SILHOUETTE
                .speed_level(SpeedMmS::new(s).unwrap(), SpeedMmS::new(max).unwrap())
        };
        assert_eq!(level(300, 300), 10);
        assert_eq!(level(120, 300), 4);
        assert_eq!(level(135, 300), 5, "4.5 rounds up");
        assert_eq!(level(1, 300), 1, "never below 1");
        assert_eq!(level(800, 300), 10, "never above the levels");
        assert!(GpglSettings::new(30, 10).is_none());
        assert_eq!(GpglSettings::new(100, 10), Some(GpglSettings::GRAPHTEC));
    }
}
