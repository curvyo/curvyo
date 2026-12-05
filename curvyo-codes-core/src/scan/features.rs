//! What the static checks need to know about a QR code as stored: its version, how many modules the
//! logo clears against the error correction budget, where its ink lies and the size of its smallest
//! dark part and light gap (criteria 56 to 58, ADR 0108 amendment A6). Read from the stored values:
//! nothing is encoded or styled except for the logo's share, which needs the module grid.

use curvyo_extension_core::StoredParams;

use crate::clear_area::{self, ClearArea, LogoShape};
use crate::qr::{EcLevel, encode, schema as qr_schema};
use crate::style::ModuleShape;
use crate::values::Values;

/// The smallest dark part and the smallest light gap of a code, in millimetres: an estimate from
/// the module size, the module shape and the fill (never measured on a material).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeatureSizes {
    /// The narrowest dark part: a module's width at its fill.
    pub dark_mm: f64,
    /// The narrowest light gap: between two modules that do not touch, else one module.
    pub light_mm: f64,
}

impl FeatureSizes {
    /// The smaller of the two.
    #[must_use]
    pub fn smallest_mm(self) -> f64 {
        self.dark_mm.min(self.light_mm)
    }

    /// The estimate for `shape` at `fill` (0.5 to 1) and `module_mm`: a module is `fill` of its
    /// cell wide whatever its shape; two neighbours leave `(1 - fill)` of a cell between them, and a
    /// fill of 1 leaves no gap, so the narrowest light part is the single light module.
    #[must_use]
    pub fn estimate(_shape: ModuleShape, fill: f64, module_mm: f64) -> Self {
        let gap = if fill < 1.0 - 1e-9 { 1.0 - fill } else { 1.0 };
        Self {
            dark_mm: fill * module_mm,
            light_mm: gap * module_mm,
        }
    }
}

/// How much of the error correction budget the logo clear area uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoShare {
    /// The modules the clear area clears.
    pub cleared: usize,
    /// The most it may clear ([`clear_area::budget`]).
    pub budget: usize,
    /// The error correction level.
    pub level: EcLevel,
}

/// The facts of one stored QR code, read from its values.
#[derive(Debug, Clone)]
pub struct SymbolFacts {
    /// One module in millimetres.
    pub module_mm: f64,
    /// The quiet zone in modules.
    pub quiet: u32,
    /// Light modules on a dark ground.
    pub inverted: bool,
    /// The smallest features.
    pub features: FeatureSizes,
    params: StoredParams,
    logo_on: bool,
}

impl SymbolFacts {
    /// The facts of the code with the stored `params`.
    #[must_use]
    pub fn of(params: &StoredParams) -> Self {
        let schema = qr_schema_rows();
        let values = Values::read(&schema, params);
        let shape =
            ModuleShape::from_id(&values.choice("module_shape")).unwrap_or(ModuleShape::Square);
        let fill = f64::from(values.percent("module_fill")) / 100.0;
        let module_mm = values.mm("module_size");
        Self {
            module_mm,
            quiet: values.count("quiet_zone"),
            inverted: values.switch("inverted"),
            features: FeatureSizes::estimate(shape, fill, module_mm),
            params: params.clone(),
            logo_on: values.switch("logo"),
        }
    }

    /// How much of the error correction budget the logo clear area uses; `None` without a logo or
    /// when the content cannot be encoded. This encodes the content once (10 ms at version 40).
    #[must_use]
    pub fn logo_share(&self) -> Option<LogoShare> {
        if !self.logo_on {
            return None;
        }
        let schema = qr_schema_rows();
        let values = Values::read(&schema, &self.params);
        let level = EcLevel::from_id(&values.choice("ec")).unwrap_or(EcLevel::M);
        let grid = encode(&values.text("content"), level).ok()?;
        let area = ClearArea {
            shape: LogoShape::from_id(&values.choice("logo_shape")).unwrap_or(LogoShape::Circle),
            size: values.percent("logo_size").unsigned_abs(),
            margin: values.count("logo_margin"),
        };
        Some(LogoShare {
            cleared: clear_area::count(&grid, area),
            budget: clear_area::budget(&grid),
            level,
        })
    }
}

fn qr_schema_rows() -> Vec<curvyo_extension_core::Param> {
    qr_schema::groups()
        .into_iter()
        .flat_map(|group| group.params)
        .collect()
}
