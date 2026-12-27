//! The DXF R12 writer for the Brother `ScanNCut` (`specs/0159-cutting-plotter` criterion 78,
//! `adrs.md` PL27): Curvyo's own ASCII DXF text, one layer per operation, each path a `POLYLINE`
//! in mm from the work area's bottom-left corner with Y up, no handles and no date.

use std::fmt::Write as _;

use crate::units::micrometres;

use super::job::{Kind, PlotterJob, PlotterOperation, PointUm};

/// The longest layer name R12 takes.
pub const MAX_LAYER_CHARS: usize = 31;

/// The DXF of `job` on a page of the job's size: each path once (the `ScanNCut` sets the passes),
/// every Perforate dash its own open polyline, a closed path flagged closed without its repeated
/// end point. Lines end in CRLF, DXF's own convention.
#[must_use]
pub fn write_dxf(job: &PlotterJob) -> String {
    let height_um = micrometres(job.size.height.0);
    let width_um = micrometres(job.size.width.0);
    let runs: Vec<_> = job
        .operations
        .iter()
        .filter(|run| !run.paths.is_empty())
        .collect();
    let mut taken: Vec<String> = Vec::new();
    let layers: Vec<(String, u8)> = runs
        .iter()
        .map(|run| (layer_name(&run.name, &mut taken), colour_of(run.kind)))
        .collect();
    let mut out = Dxf::default();
    header_and_tables(&mut out, width_um, height_um, &layers);
    entities(&mut out, &runs, &layers, height_um);
    out.pairs(&[(0, "ENDSEC"), (0, "EOF")]);
    out.text
}

/// The header section (the page's extent) and the tables (the line type and one layer per run).
fn header_and_tables(out: &mut Dxf, width_um: i64, height_um: i64, layers: &[(String, u8)]) {
    out.pairs(&[
        (0, "SECTION"),
        (2, "HEADER"),
        (9, "$ACADVER"),
        (1, "AC1009"),
    ]);
    out.pair(9, "$EXTMIN");
    out.point(0, 0);
    out.pair(9, "$EXTMAX");
    out.point(width_um, height_um);
    out.pairs(&[(0, "ENDSEC"), (0, "SECTION"), (2, "TABLES")]);
    out.pairs(&[(0, "TABLE"), (2, "LTYPE"), (70, "1")]);
    out.pairs(&[
        (0, "LTYPE"),
        (2, "CONTINUOUS"),
        (70, "0"),
        (3, "Solid line"),
    ]);
    out.pairs(&[(72, "65"), (73, "0"), (40, "0.0"), (0, "ENDTAB")]);
    out.pairs(&[(0, "TABLE"), (2, "LAYER")]);
    out.pair(70, &layers.len().to_string());
    for (name, colour) in layers {
        out.pairs(&[(0, "LAYER"), (2, name), (70, "0")]);
        out.pair(62, &colour.to_string());
        out.pair(6, "CONTINUOUS");
    }
    out.pairs(&[
        (0, "ENDTAB"),
        (0, "ENDSEC"),
        (0, "SECTION"),
        (2, "ENTITIES"),
    ]);
}

/// The entities section: one polyline per piece, on the layer of its run.
fn entities(out: &mut Dxf, runs: &[&PlotterOperation], layers: &[(String, u8)], height_um: i64) {
    for (run, (layer, _)) in runs.iter().zip(layers) {
        for piece in run.paths.iter().flat_map(|path| &path.pieces) {
            let closed = piece.len() > 2 && piece.first() == piece.last();
            let points = if closed {
                &piece[..piece.len() - 1]
            } else {
                &piece[..]
            };
            if points.len() < 2 {
                continue;
            }
            out.pairs(&[(0, "POLYLINE"), (8, layer), (66, "1")]);
            out.pair(70, if closed { "1" } else { "0" });
            out.point(0, 0);
            for p in points {
                out.pairs(&[(0, "VERTEX"), (8, layer)]);
                let PointUm { x, y } = *p;
                out.point(x, height_um - y);
            }
            out.pairs(&[(0, "SEQEND"), (8, layer)]);
        }
    }
}

/// The DXF text as it grows.
#[derive(Default)]
struct Dxf {
    text: String,
}

impl Dxf {
    /// One group code and its value, the code right-aligned in three columns as R12 writes it.
    fn pair(&mut self, code: u16, value: &str) {
        let _ = write!(self.text, "{code:>3}\r\n{value}\r\n");
    }

    fn pairs(&mut self, pairs: &[(u16, &str)]) {
        for &(code, value) in pairs {
            self.pair(code, value);
        }
    }

    /// A point as codes 10, 20 and 30 (Z 0) in mm.
    fn point(&mut self, x_um: i64, y_um: i64) {
        self.pair(10, &mm(x_um));
        self.pair(20, &mm(y_um));
        self.pair(30, "0.000");
    }
}

/// `um` in mm with three fixed decimals from whole µm, so `-0.000` never appears.
fn mm(um: i64) -> String {
    let sign = if um < 0 { "-" } else { "" };
    let abs = um.unsigned_abs();
    format!("{sign}{}.{:03}", abs / 1000, abs % 1000)
}

/// The layer colour of `kind` (criterion 78): Cut 1 (red), Perforate 6, Draw and the others 7.
const fn colour_of(kind: Kind) -> u8 {
    match kind {
        Kind::Cut => 1,
        Kind::Perforate => 6,
        _ => 7,
    }
}

/// A layer name from `name` (criterion 78): letters, digits, `_` and `-`, anything else `_`, at
/// most 31 characters; a name already `taken` (case aside, as DXF compares them) gets `_2`, `_3`.
fn layer_name(name: &str, taken: &mut Vec<String>) -> String {
    let base: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(MAX_LAYER_CHARS)
        .collect();
    let base = if base.is_empty() {
        "_".to_owned()
    } else {
        base
    };
    let free = |n: &str, taken: &[String]| !taken.iter().any(|t| t.eq_ignore_ascii_case(n));
    let mut layer = base.clone();
    let mut n = 2;
    while !free(&layer, taken) {
        let suffix = format!("_{n}");
        let keep = MAX_LAYER_CHARS - suffix.len();
        layer = format!("{}{suffix}", &base[..base.len().min(keep)]);
        n += 1;
    }
    taken.push(layer.clone());
    layer
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_names_are_cleaned_cut_and_made_unique() {
        let mut taken = Vec::new();
        assert_eq!(layer_name("Cut 1", &mut taken), "Cut_1");
        assert_eq!(layer_name("Cut_1", &mut taken), "Cut_1_2");
        assert_eq!(layer_name("cut 1", &mut taken), "cut_1_3");
        assert_eq!(layer_name("Größe", &mut taken), "Gr__e");
        let long = "A".repeat(40);
        assert_eq!(layer_name(&long, &mut taken), "A".repeat(31));
        assert_eq!(
            layer_name(&long, &mut taken),
            format!("{}_2", "A".repeat(29))
        );
    }

    #[test]
    fn millimetres_have_three_decimals_and_no_negative_zero() {
        assert_eq!(mm(0), "0.000");
        assert_eq!(mm(1_234_567), "1234.567");
        assert_eq!(mm(-5), "-0.005");
        assert_eq!(mm(296_000), "296.000");
    }
}
