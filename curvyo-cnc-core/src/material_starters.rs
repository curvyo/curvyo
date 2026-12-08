//! The nine starter CNC materials, compiled in with fixed ids, never written to disk and
//! read-only (`specs/hhhm-cnc-materials` criterion 3, `adrs.md` MR13).
//!
//! **Source of every number: the customer's table book, 2026-12-08** (cutting speed in m/min and
//! feed per tooth in whole micrometres; the notes are his words). They are his values, not
//! estimates. A starter changes only in a release.

use crate::material::CncMaterial;
use crate::units::{CuttingSpeed, FeedPerTooth, Span};

/// Where the starters' numbers come from, shown on a starter and on the About page.
pub const STARTER_SOURCE: &str = "customer's table book, 2026-12-08";

/// One starter: id, name, cutting speed min and max (m/min), feed per tooth min and max (um), note.
type Row = (&'static str, &'static str, u16, u16, u16, u16, &'static str);

const STARTERS: [Row; 9] = [
    ("builtin-softwood", "Softwood", 300, 500, 25, 100, ""),
    ("builtin-hardwood", "Hardwood", 200, 450, 20, 90, ""),
    ("builtin-mdf", "MDF / HDF", 250, 500, 50, 600, ""),
    (
        "builtin-plywood",
        "Plywood / chipboard",
        250,
        500,
        50,
        300,
        "",
    ),
    (
        "builtin-acrylic",
        "Acrylic",
        200,
        500,
        30,
        100,
        "best with a single-flute cutter and compressed air or minimum-quantity lubrication",
    ),
    ("builtin-brass", "Brass", 120, 250, 20, 60, ""),
    (
        "builtin-copper",
        "Copper",
        80,
        180,
        15,
        40,
        "1 or 2 flutes and minimum-quantity lubrication",
    ),
    (
        "builtin-steel",
        "Steel (various)",
        50,
        120,
        10,
        50,
        "rough values; fine tuning is the user's business",
    ),
    (
        "builtin-stainless",
        "Stainless steel",
        40,
        80,
        10,
        30,
        "feed as constant as possible: cut, do not rub; needs the user's judgement",
    ),
];

/// The ids of the starters, in the order they are listed.
pub const STARTER_IDS: [&str; 9] = [
    "builtin-softwood",
    "builtin-hardwood",
    "builtin-mdf",
    "builtin-plywood",
    "builtin-acrylic",
    "builtin-brass",
    "builtin-copper",
    "builtin-steel",
    "builtin-stainless",
];

fn material(row: &Row) -> CncMaterial {
    let (id, name, vc_min, vc_max, fz_min, fz_max, note) = *row;
    let mut m = CncMaterial::new(id, name, 0);
    // invariant: the table's numbers lie within their units' ranges, minimum below maximum
    let cutting = CuttingSpeed::new(u64::from(vc_min)).zip(CuttingSpeed::new(u64::from(vc_max)));
    let fz = FeedPerTooth::from_um(u64::from(fz_min)).zip(FeedPerTooth::from_um(u64::from(fz_max)));
    m.cutting = cutting
        .and_then(|(min, max)| Span::new(min, max))
        .unwrap_or_else(|| unreachable!());
    m.fz = fz
        .and_then(|(min, max)| Span::new(min, max))
        .unwrap_or_else(|| unreachable!());
    note.clone_into(&mut m.note);
    m
}

/// The starters in their fixed order (criterion 3).
#[must_use]
pub fn starters() -> Vec<CncMaterial> {
    STARTERS.iter().map(material).collect()
}

/// The starter `id`.
#[must_use]
pub fn starter(id: &str) -> Option<CncMaterial> {
    STARTERS.iter().find(|row| row.0 == id).map(material)
}

/// Whether `id` names a starter.
#[must_use]
pub fn is_starter(id: &str) -> bool {
    STARTER_IDS.contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Criterion 3: the nine starters with exactly the customer's numbers, in his order.
    #[test]
    fn c3_the_nine_starters_hold_the_customers_numbers_in_order() {
        let table = [
            ("Softwood", 300, 500, 0.025, 0.1),
            ("Hardwood", 200, 450, 0.02, 0.09),
            ("MDF / HDF", 250, 500, 0.05, 0.6),
            ("Plywood / chipboard", 250, 500, 0.05, 0.3),
            ("Acrylic", 200, 500, 0.03, 0.1),
            ("Brass", 120, 250, 0.02, 0.06),
            ("Copper", 80, 180, 0.015, 0.04),
            ("Steel (various)", 50, 120, 0.01, 0.05),
            ("Stainless steel", 40, 80, 0.01, 0.03),
        ];
        let all = starters();
        assert_eq!(all.len(), table.len());
        for (m, (name, vc_min, vc_max, fz_min, fz_max)) in all.iter().zip(table) {
            assert_eq!(m.name, name);
            assert_eq!(
                (m.cutting.min().get(), m.cutting.max().get()),
                (vc_min, vc_max),
                "{name}"
            );
            assert_eq!(
                (m.fz.min().mm(), m.fz.max().mm()),
                (fz_min, fz_max),
                "{name}"
            );
            assert!(is_starter(&m.id) && starter(&m.id).as_ref() == Some(m));
        }
        let notes: Vec<&str> = all.iter().map(|m| m.note.as_str()).collect();
        assert_eq!(notes.iter().filter(|n| !n.is_empty()).count(), 4);
        assert!(all[4].note.starts_with("best with a single-flute cutter"));
        assert!(starter("default").is_none() && !is_starter("default"));
        assert_eq!(STARTER_SOURCE, "customer's table book, 2026-12-08");
    }
}
