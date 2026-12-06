//! The built-in machine profiles of embroidery, in code only and never written to a file (ADR 0038
//! §4, ADR 0097 §11 step G2, `specs/0160-embroidery` criterion 2).

use curvyo_document_core::DocumentSize;

use curvyo_library_core::NamedArea;

use crate::formats::OutputFormat;
use crate::profile::{DST_MAX_STITCH, EmbroideryProfile, EmbroideryValues, StitchesPerMin};

/// One built-in profile: its id (not a UUID, as `generic-laser` is not) and its name; its values
/// come from [`Builtin::profile`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Builtin {
    /// The stable id.
    pub id: &'static str,
    /// The name the profile pick shows.
    pub name: &'static str,
}

/// 600 stitches per minute (fact 2, Proposal).
const EU7_SPEED: u64 = 600;

impl Builtin {
    /// The built-in as a profile: DST, the work areas 150 x 250 and 100 x 100 mm, 12.1 mm, 600
    /// stitches per minute.
    #[must_use]
    pub fn profile(&self) -> EmbroideryProfile {
        EmbroideryProfile {
            id: self.id.to_owned(),
            modified: 0,
            values: EmbroideryValues {
                name: self.name.to_owned(),
                output_format: OutputFormat::Dst,
                work_areas: vec![
                    area("150 x 250 mm", 150.0, 250.0),
                    area("100 x 100 mm", 100.0, 100.0),
                ],
                max_stitch: DST_MAX_STITCH,
                // invariant: 600 lies within 100 to 1 500
                speed: StitchesPerMin::new(EU7_SPEED).unwrap_or_else(|| unreachable!()),
            },
        }
    }

    /// The size of a new page that takes this profile.
    #[must_use]
    pub fn page_size(&self) -> DocumentSize {
        self.profile().values.page_size()
    }
}

/// The built-in work area `name`.
fn area(name: &str, width: f64, height: f64) -> NamedArea {
    // invariant: the literals above are inside the 10 to 10 000 mm range
    NamedArea::new(name, width, height).unwrap_or_else(|| unreachable!())
}

/// The built-in W6 EU7: its page is the 150 x 250 mm work area, or the 100 x 100 mm one.
pub const W6_EU7: Builtin = Builtin {
    id: "w6-eu7",
    name: "W6 EU7",
};

/// Every built-in, in list order.
pub const BUILTINS: &[Builtin] = &[W6_EU7];

/// The profile a new page takes (criterion 1).
pub const DEFAULT_BUILTIN: Builtin = W6_EU7;

/// The built-in of id `id`.
#[must_use]
pub fn builtin(id: &str) -> Option<EmbroideryProfile> {
    BUILTINS.iter().find(|b| b.id == id).map(Builtin::profile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_w6_eu7_has_dst_two_work_areas_12_1_mm_and_600_stitches_per_minute() {
        let eu7 = builtin("w6-eu7").unwrap();
        assert_eq!(eu7.values.name, "W6 EU7");
        assert_eq!(eu7.values.output_format, OutputFormat::Dst);
        let names: Vec<&str> = eu7
            .values
            .work_areas
            .iter()
            .map(|a| a.name.as_str())
            .collect();
        assert_eq!(names, ["150 x 250 mm", "100 x 100 mm"]);
        assert_eq!(
            eu7.values.page_size_of(1),
            DocumentSize::from_mm(100.0, 100.0)
        );
        assert_eq!(eu7.values.max_stitch.mm(), 12.1);
        assert_eq!(eu7.values.speed.get(), 600);
        assert_eq!(W6_EU7.page_size(), DocumentSize::from_mm(150.0, 250.0));
        assert_eq!(DEFAULT_BUILTIN.id, "w6-eu7");
        assert!(eu7.values.is_valid());
    }
}
