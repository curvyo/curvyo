//! The six built-in fabrics (`specs/0160-embroidery` criterion 96, `adrs.md` EM24; values from
//! common digitising practice, Proposal), in code only with fixed ids and never written (ADR 0038
//! §4).

use crate::fabric::{CentiMm, Fabric, FabricValues, SatinUnderlay, Stabiliser};

/// One built-in fabric: a fixed id, its name and values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinFabric {
    /// The stable id (not a UUID).
    pub id: &'static str,
    /// The name.
    pub name: &'static str,
    /// The values.
    pub values: FabricValues,
}

impl BuiltinFabric {
    /// The built-in as a fabric.
    #[must_use]
    pub fn fabric(&self) -> Fabric {
        Fabric {
            id: self.id.to_owned(),
            modified: 0,
            name: self.name.to_owned(),
            values: self.values,
        }
    }
}

const fn values(
    densities: (u16, u16, u16),
    fill_underlay: bool,
    satin: (bool, bool, bool),
    stabiliser: Stabiliser,
    topping: bool,
) -> FabricValues {
    FabricValues {
        fill_density: CentiMm(densities.0),
        satin_density: CentiMm(densities.1),
        pull_comp: CentiMm(densities.2),
        fill_underlay,
        satin_underlay: SatinUnderlay {
            centre_walk: satin.0,
            contour: satin.1,
            zigzag: satin.2,
        },
        stabiliser,
        topping,
    }
}

/// Woven cotton, the values a new fabric starts from (UX E38).
pub const WOVEN_COTTON: BuiltinFabric = BuiltinFabric {
    id: "woven-cotton",
    name: "Woven cotton",
    values: values(
        (40, 40, 20),
        true,
        (true, false, false),
        Stabiliser::TearAway,
        false,
    ),
};

/// Knit (T-shirt).
pub const KNIT: BuiltinFabric = BuiltinFabric {
    id: "knit",
    name: "Knit (T-shirt)",
    values: values(
        (40, 40, 30),
        true,
        (true, false, true),
        Stabiliser::CutAway,
        false,
    ),
};

/// Every built-in fabric in criterion 96's order.
pub const FABRIC_BUILTINS: [BuiltinFabric; 6] = [
    WOVEN_COTTON,
    KNIT,
    BuiltinFabric {
        id: "denim",
        name: "Denim",
        values: values(
            (40, 40, 20),
            true,
            (false, true, false),
            Stabiliser::TearAway,
            false,
        ),
    },
    BuiltinFabric {
        id: "towel",
        name: "Towel (terry)",
        values: values(
            (35, 35, 30),
            true,
            (false, true, true),
            Stabiliser::TearAway,
            true,
        ),
    },
    BuiltinFabric {
        id: "felt",
        name: "Felt",
        values: values(
            (45, 45, 10),
            false,
            (false, false, false),
            Stabiliser::None,
            false,
        ),
    },
    BuiltinFabric {
        id: "fleece",
        name: "Fleece",
        values: values(
            (40, 40, 30),
            true,
            (true, false, true),
            Stabiliser::CutAway,
            true,
        ),
    },
];

/// The built-in fabric `id`.
#[must_use]
pub fn builtin_fabric(id: &str) -> Option<Fabric> {
    FABRIC_BUILTINS
        .iter()
        .find(|b| b.id == id)
        .map(BuiltinFabric::fabric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c96_six_built_ins_in_order_with_their_values() {
        let names: Vec<&str> = FABRIC_BUILTINS.iter().map(|b| b.name).collect();
        assert_eq!(
            names,
            [
                "Woven cotton",
                "Knit (T-shirt)",
                "Denim",
                "Towel (terry)",
                "Felt",
                "Fleece"
            ]
        );
        let towel = builtin_fabric("towel").unwrap().values;
        assert_eq!(towel.fill_density, CentiMm(35));
        assert_eq!(towel.satin_underlay_text(), "Contour + Zigzag");
        assert!(towel.topping);
        let felt = builtin_fabric("felt").unwrap().values;
        assert_eq!(
            (felt.pull_comp, felt.fill_underlay, felt.stabiliser),
            (CentiMm(10), false, Stabiliser::None)
        );
        for b in FABRIC_BUILTINS {
            assert!(
                crate::fabric_file::values_valid(&b.values),
                "{} in range",
                b.name
            );
        }
    }
}
