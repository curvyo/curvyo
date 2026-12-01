//! The built-in machine profiles of the cutting plotter, in code only and never written to a
//! file (ADR 0038 §4, ADR 0097 §11 step G2, `specs/0159-cutting-plotter` criterion 2).

use curvyo_document_core::DocumentSize;
use curvyo_library_core::{Connection, NamedArea};

use crate::numbers::{PressurePct, SpeedMmS};
use crate::picks::Carriage;
use crate::profile::{
    CutcutgoSettings, CutterProfile, CutterValues, ForceRange, GpglSettings, OriginCorner,
    OutputFormat,
};

/// One built-in profile: its id (not a UUID, as `generic-laser` is not), its name and its
/// values in code; [`Builtin::profile`] makes the profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Builtin {
    /// The stable id.
    pub id: &'static str,
    /// The name the profile pick shows.
    pub name: &'static str,
    /// The work areas: name, width and height in mm; the first the default.
    areas: &'static [(&'static str, f64, f64)],
    /// The corner the machine counts from.
    origin: OriginCorner,
    /// What Export job file writes.
    format: OutputFormat,
    /// The force range: lowest and highest.
    force: (u64, u64),
    /// The highest speed in mm/s.
    max_speed: u64,
    /// The tool carriages (criterion 69).
    carriages: u8,
    /// The GP-GL numbers (criterion 74).
    gpgl: GpglSettings,
    /// The carriage a Cut defaults to (criterion 69, lead decision 2026-12-01).
    cut_carriage: Carriage,
}

impl Builtin {
    /// The built-in as a profile (Proposal values: 40 %, 200 mm/s).
    #[must_use]
    pub fn profile(&self) -> CutterProfile {
        // invariant: the literals of the table are inside their ranges
        let speed = |n| SpeedMmS::new(n).unwrap_or_else(|| unreachable!());
        let maker = self.format == OutputFormat::DesignSpaceSvg;
        CutterProfile {
            id: self.id.to_owned(),
            modified: 0,
            values: CutterValues {
                name: self.name.to_owned(),
                work_areas: self
                    .areas
                    .iter()
                    .map(|&(name, w, h)| area(name, w, h))
                    .collect(),
                origin: self.origin,
                output_format: self.format,
                force: ForceRange::new(self.force.0, self.force.1)
                    .unwrap_or_else(|| unreachable!()),
                max_speed: speed(self.max_speed),
                default_pressure: PressurePct::new(40).unwrap_or_else(|| unreachable!()),
                default_speed: speed(self.max_speed.min(200)),
                connection: Connection::default(),
                // Criterion 45: the Maker 3 has every tool, HPGL and GPGL machines none.
                tools: if maker {
                    crate::tools::Tool::ALL.to_vec()
                } else {
                    Vec::new()
                },
                carriages: self.carriages,
                gpgl: self.gpgl,
                cutcutgo: CutcutgoSettings::DEFAULT,
                cut_carriage: self.cut_carriage,
            },
        }
    }

    /// The size of a new page that takes this profile: its first work area.
    #[must_use]
    pub fn page_size(&self) -> DocumentSize {
        self.profile().values.page_size()
    }
}

/// The built-in Cricut Maker 3 (criterion 2): Design Space SVG, the 11.5 in cut areas of the
/// 12 x 12 and 12 x 24 in mats as its two work areas.
pub const CRICUT_MAKER_3: Builtin = Builtin {
    id: "cricut-maker-3",
    name: "Cricut Maker 3",
    areas: &[
        ("12 x 12 in mat", 292.1, 292.1),
        ("12 x 24 in mat", 292.1, 596.9),
    ],
    origin: OriginCorner::TopLeft,
    format: OutputFormat::DesignSpaceSvg,
    force: (1, 100),
    max_speed: 800,
    carriages: 1,
    gpgl: GpglSettings::SILHOUETTE,
    cut_carriage: Carriage::Tool1,
};

/// The built-in Generic HPGL cutter (criterion 2): HPGL, 600 x 1000 mm, origin bottom left.
pub const GENERIC_HPGL_CUTTER: Builtin = Builtin {
    id: "generic-hpgl-cutter",
    name: "Generic HPGL cutter",
    areas: &[("Work area", 600.0, 1000.0)],
    origin: OriginCorner::BottomLeft,
    format: OutputFormat::Hpgl,
    force: (1, 80),
    max_speed: 800,
    carriages: 1,
    gpgl: GpglSettings::SILHOUETTE,
    cut_carriage: Carriage::Tool1,
};

/// The Silhouette mats of the Cameo 4 and 5 (criterion 67): 12 x 12 and 12 x 24 in.
const CAMEO_MATS: &[(&str, f64, f64)] = &[
    ("12 x 12 in mat", 304.8, 304.8),
    ("12 x 24 in mat", 304.8, 609.6),
];

/// The built-in Silhouette Cameo 4 (criterion 67): GPGL, two carriages, force 1 to 33, top speed
/// 300 mm/s (`plan.md` P6 sources).
pub const SILHOUETTE_CAMEO_4: Builtin = Builtin {
    id: "silhouette-cameo-4",
    name: "Silhouette Cameo 4",
    areas: CAMEO_MATS,
    origin: OriginCorner::TopLeft,
    format: OutputFormat::Gpgl,
    force: (1, 33),
    max_speed: 300,
    carriages: 2,
    gpgl: GpglSettings::SILHOUETTE,
    cut_carriage: Carriage::Tool1,
};

/// The built-in Silhouette Cameo 5 (criterion 67): as the Cameo 4, top speed 400 mm/s; a Cut
/// and a Perforate default to Tool 2, since Tool 1 holds only 300 gf and Tool 2 5 kgf, and a Draw
/// to Tool 1 (lead decisions 2026-12-01).
pub const SILHOUETTE_CAMEO_5: Builtin = Builtin {
    id: "silhouette-cameo-5",
    name: "Silhouette Cameo 5",
    max_speed: 400,
    cut_carriage: Carriage::Tool2,
    ..SILHOUETTE_CAMEO_4
};

/// The built-in Silhouette Portrait 3 (criterion 67): the 8 x 12 in mat.
pub const SILHOUETTE_PORTRAIT_3: Builtin = Builtin {
    id: "silhouette-portrait-3",
    name: "Silhouette Portrait 3",
    areas: &[("8 x 12 in mat", 203.2, 304.8)],
    ..SILHOUETTE_CAMEO_4
};

/// The built-in Graphtec CE6000-60 Plus (criterion 67): GPGL, one carriage, a 1 m piece of its
/// 584 mm roll, force 1 to 38, top speed 900 mm/s, the 0.1 mm GP-GL step.
pub const GRAPHTEC_CE6000_60_PLUS: Builtin = Builtin {
    id: "graphtec-ce6000-60-plus",
    name: "Graphtec CE6000-60 Plus",
    areas: &[("Roll, 1 m", 584.0, 1000.0)],
    origin: OriginCorner::TopLeft,
    format: OutputFormat::Gpgl,
    force: (1, 38),
    max_speed: 900,
    carriages: 1,
    gpgl: GpglSettings::GRAPHTEC,
    cut_carriage: Carriage::Tool1,
};

/// The built-in Brother `ScanNCut` SDX (criterion 76): DXF, the published cutting areas of its 12 x
/// 12 and 12 x 24 in mats, origin top left; it sets pressure and speed itself, so the force range
/// and top speed are kept and unused.
pub const BROTHER_SCANNCUT_SDX: Builtin = Builtin {
    id: "brother-scanncut-sdx",
    name: "Brother ScanNCut SDX",
    areas: &[
        ("12 x 12 in mat", 296.0, 296.0),
        ("12 x 24 in mat", 296.0, 601.0),
    ],
    origin: OriginCorner::TopLeft,
    format: OutputFormat::Dxf,
    force: (1, 100),
    max_speed: 300,
    carriages: 1,
    gpgl: GpglSettings::SILHOUETTE,
    cut_carriage: Carriage::Tool1,
};

/// The built-in Cricut Maker with `CutcutGo` (criterion 84): the Maker 3's work areas, origin top
/// left, the clamps A and B; force kept and unused (`CutcutGo` has no force command), top speed
/// 25 mm/s (`CutcutGo`'s GRBL max rate of 1500 mm/min, `plan.md` P8 sources).
pub const CRICUT_MAKER_CUTCUTGO: Builtin = Builtin {
    id: "cricut-maker-cutcutgo",
    name: "Cricut Maker (CutcutGo)",
    format: OutputFormat::CutcutGo,
    max_speed: 25,
    ..CRICUT_MAKER_3
};

/// The built-in work area `name`.
fn area(name: &str, width: f64, height: f64) -> NamedArea {
    // invariant: the literals above are inside the 10 to 10 000 mm range
    NamedArea::new(name, width, height).unwrap_or_else(|| unreachable!())
}

/// Every built-in, in list order (criterion 67).
pub const BUILTINS: &[Builtin] = &[
    CRICUT_MAKER_3,
    GENERIC_HPGL_CUTTER,
    SILHOUETTE_CAMEO_4,
    SILHOUETTE_CAMEO_5,
    SILHOUETTE_PORTRAIT_3,
    GRAPHTEC_CE6000_60_PLUS,
    BROTHER_SCANNCUT_SDX,
    CRICUT_MAKER_CUTCUTGO,
];

/// The profile a new page takes (criterion 1).
pub const DEFAULT_BUILTIN: Builtin = CRICUT_MAKER_3;

/// The built-in of id `id`.
#[must_use]
pub fn builtin(id: &str) -> Option<CutterProfile> {
    BUILTINS.iter().find(|b| b.id == id).map(Builtin::profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtins_have_their_ids_names_formats_and_page_sizes() {
        let maker = builtin("cricut-maker-3").unwrap();
        assert_eq!(maker.values.name, "Cricut Maker 3");
        assert_eq!(maker.values.output_format, OutputFormat::DesignSpaceSvg);
        let names: Vec<&str> = maker
            .values
            .work_areas
            .iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(names, ["12 x 12 in mat", "12 x 24 in mat"]);
        assert_eq!(
            maker.values.page_size_of(1),
            DocumentSize::from_mm(292.1, 596.9)
        );
        assert_eq!(
            CRICUT_MAKER_3.page_size(),
            DocumentSize::from_mm(292.1, 292.1)
        );
        let hpgl = builtin("generic-hpgl-cutter").unwrap();
        assert_eq!(hpgl.values.name, "Generic HPGL cutter");
        assert_eq!(hpgl.values.output_format, OutputFormat::Hpgl);
        assert_eq!(hpgl.values.origin, OriginCorner::BottomLeft);
        assert_eq!(hpgl.values.work_areas.len(), 1);
        assert_eq!(
            GENERIC_HPGL_CUTTER.page_size(),
            DocumentSize::from_mm(600.0, 1000.0)
        );
        assert_eq!(DEFAULT_BUILTIN.id, "cricut-maker-3");
        assert!(maker.values.is_valid() && hpgl.values.is_valid());
    }

    /// Criterion 67: four GPGL built-ins after the Maker 3 and the Generic HPGL cutter.
    #[test]
    fn c67_the_gpgl_builtins_follow_with_their_areas_and_carriages() {
        let names: Vec<&str> = BUILTINS.iter().map(|b| b.name).collect();
        assert_eq!(
            names,
            [
                "Cricut Maker 3",
                "Generic HPGL cutter",
                "Silhouette Cameo 4",
                "Silhouette Cameo 5",
                "Silhouette Portrait 3",
                "Graphtec CE6000-60 Plus",
                "Brother ScanNCut SDX",
                "Cricut Maker (CutcutGo)"
            ]
        );
        let cameo = SILHOUETTE_CAMEO_5.profile().values;
        assert_eq!(cameo.output_format, OutputFormat::Gpgl);
        assert_eq!(cameo.page_size(), DocumentSize::from_mm(304.8, 304.8));
        assert_eq!(cameo.page_size_of(1), DocumentSize::from_mm(304.8, 609.6));
        assert_eq!((cameo.carriages, cameo.force.max()), (2, 33));
        assert!(cameo.two_carriages() && cameo.tools.is_empty());
        let portrait = SILHOUETTE_PORTRAIT_3.profile().values;
        assert_eq!(portrait.page_size(), DocumentSize::from_mm(203.2, 304.8));
        let graphtec = GRAPHTEC_CE6000_60_PLUS.profile().values;
        assert_eq!(graphtec.page_size(), DocumentSize::from_mm(584.0, 1000.0));
        assert_eq!(graphtec.carriages, 1);
        assert!(!graphtec.two_carriages());
        assert_eq!(graphtec.gpgl, GpglSettings::GRAPHTEC);
        assert_eq!(graphtec.origin, OriginCorner::TopLeft);
        assert!(BUILTINS.iter().all(|b| b.profile().values.is_valid()));
    }

    /// Criterion 76: the `ScanNCut` after the GPGL machines, DXF, its two mats, top left, Cut,
    /// Perforate and Draw offered and no Score.
    #[test]
    fn c76_the_scanncut_is_built_in_with_dxf_and_its_mats() {
        use crate::operation::OpKind;
        use crate::tools::kind_offered;
        assert_eq!(BUILTINS[6].name, "Brother ScanNCut SDX");
        let v = builtin("brother-scanncut-sdx").unwrap().values;
        assert_eq!(v.output_format, OutputFormat::Dxf);
        assert_eq!(v.page_size(), DocumentSize::from_mm(296.0, 296.0));
        assert_eq!(v.page_size_of(1), DocumentSize::from_mm(296.0, 601.0));
        assert_eq!(v.origin, OriginCorner::TopLeft);
        assert!(v.output_format.sets_numbers() && !v.output_format.has_materials());
        let kinds: Vec<OpKind> = OpKind::ALL
            .into_iter()
            .filter(|k| kind_offered(*k, &v))
            .collect();
        assert_eq!(kinds, [OpKind::Cut, OpKind::Perforate, OpKind::Draw]);
    }

    /// Criteria 84, 85: the `CutcutGo` Maker after the `ScanNCut`, the Maker 3's work areas,
    /// origin top left, the field defaults, Cut, Perforate, Score and Draw, Pressure not written.
    #[test]
    fn c84_the_cutcutgo_maker_is_built_in_with_its_z_and_margin_defaults() {
        use crate::operation::OpKind;
        use crate::tools::kind_offered;
        assert_eq!(
            BUILTINS.last().map(|b| b.name),
            Some("Cricut Maker (CutcutGo)")
        );
        let v = builtin("cricut-maker-cutcutgo").unwrap().values;
        assert_eq!(v.output_format, OutputFormat::CutcutGo);
        assert_eq!(v.work_areas, CRICUT_MAKER_3.profile().values.work_areas);
        assert_eq!(v.origin, OriginCorner::TopLeft);
        assert_eq!(v.cutcutgo, CutcutgoSettings::DEFAULT);
        let c = v.cutcutgo;
        assert_eq!(
            (
                c.tool_up_mm(),
                c.tool_down_mm(),
                c.z_feed(),
                c.left_margin_mm()
            ),
            (0.0, -10.0, 10, 40.0)
        );
        let f = v.output_format;
        assert!(!f.sets_numbers() && !f.writes_pressure() && f.has_clamps());
        let kinds: Vec<OpKind> = OpKind::ALL
            .into_iter()
            .filter(|k| kind_offered(*k, &v))
            .collect();
        assert_eq!(
            kinds,
            [OpKind::Cut, OpKind::Perforate, OpKind::Score, OpKind::Draw]
        );
        assert!(
            CutcutgoSettings::new(0.0, 0.0, 10, 40.0).is_none(),
            "down below up"
        );
        assert!(
            CutcutgoSettings::new(0.0, -10.0, 10, 100.5).is_none(),
            "margin 0 to 100"
        );
        assert!(v.is_valid());
    }
}
