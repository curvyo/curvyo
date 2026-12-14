//! Reads what GRBL printed for `$#` and `$G` into the points table (`specs/3q0n` S4c-C1). Pure:
//! a row the controller did not print is absent, never guessed.

use super::{PointKey, PointsTable};
use crate::millimetres::Millimetres;

fn coordinates(text: &str, scale: f64) -> [Option<Millimetres>; 3] {
    let mut out = [None; 3];
    for (slot, part) in out.iter_mut().zip(text.split(',')) {
        *slot = part
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| Millimetres(v * scale));
    }
    out
}

/// The table `hash` (the lines `$#` printed, `[G54:0.000,0.000,0.000]` and so on) and
/// `gcode_state` (the line `$G` printed, `[GC:G0 G54 ...]`) hold; `scale` turns the controller's
/// unit into millimetres (25.4 with `$13=1`). Either text may be empty.
#[must_use]
pub fn read_points(hash: &str, gcode_state: &str, scale: f64) -> PointsTable {
    let mut table = PointsTable::default();
    for line in hash.lines() {
        let Some(body) = line
            .trim()
            .strip_prefix('[')
            .and_then(|l| l.strip_suffix(']'))
        else {
            continue;
        };
        let Some((name, values)) = body.split_once(':') else {
            continue;
        };
        if name == "TLO" {
            table.tlo = values
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(|v| Millimetres(v * scale));
        } else if let Ok(key) = name.parse::<PointKey>() {
            table.offsets.insert(key, coordinates(values, scale));
        }
    }
    let state = gcode_state
        .lines()
        .find_map(|l| l.trim().strip_prefix("[GC:")?.strip_suffix(']'))
        .unwrap_or("");
    table.active = state
        .split_whitespace()
        .filter_map(|word| word.parse::<PointKey>().ok())
        .find(|key| key.system().is_some());
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    const HASH: &str = include_str!("../../tests/fixtures/points/hash.txt");
    const GC: &str = "[GC:G0 G55 G17 G21 G90 G94 M5 M9 T0 F0 S0]\n";

    fn at(table: &PointsTable, key: PointKey) -> Option<[Option<f64>; 3]> {
        table.offsets.get(&key).map(|r| r.map(|m| m.map(|m| m.0)))
    }

    #[test]
    fn s4c_c01_hash_and_gcode_state_parse_by_a_golden() {
        let table = read_points(HASH, GC, 1.0);
        assert_eq!(
            at(&table, PointKey::G54),
            Some([Some(-100.0), Some(-50.5), Some(-20.0)])
        );
        assert_eq!(
            at(&table, PointKey::G28),
            Some([Some(-1.0), Some(-2.0), Some(-3.0)])
        );
        assert_eq!(at(&table, PointKey::G92), Some([Some(0.0); 3]));
        assert_eq!(table.tlo, Some(Millimetres(1.5)));
        assert_eq!(table.active, Some(PointKey::G55));
        // A row the text does not hold is absent, a half-printed row has holes.
        assert_eq!(at(&table, PointKey::G59), None);
        assert_eq!(
            at(&table, PointKey::G30),
            Some([Some(4.0), None, Some(6.0)])
        );
    }

    #[test]
    fn s4c_c01_no_answer_is_an_empty_table_and_inches_are_scaled() {
        let empty = read_points("", "", 1.0);
        assert!(empty.offsets.is_empty() && empty.active.is_none() && empty.tlo.is_none());
        let inches = read_points("[G54:1.000,2.000,0.500]\n", "[GC:G0 G54]", 25.4);
        let row = inches.row(PointKey::G54).unwrap();
        assert!((row[0] - 25.4).abs() < 1e-9 && (row[2] - 12.7).abs() < 1e-9);
        assert_eq!(
            read_points("garbage\n[G54]\n[G54:x,y,z]", "[GC:G0 G17]", 1.0).active,
            None
        );
    }
}
