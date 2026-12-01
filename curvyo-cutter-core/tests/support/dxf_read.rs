//! A test-only DXF reader (`specs/0159-cutting-plotter` criterion 79, `adrs.md` PL27): reads a file
//! of `write_dxf` back into its header extents, layers and polylines, the points in micrometres
//! from the page's top-left corner (Y down), as the job holds them.

use curvyo_geometry_core::PointUm;

/// One polyline as read.
#[derive(Debug, PartialEq, Eq)]
pub struct ReadPolyline {
    /// Its layer.
    pub layer: String,
    /// Whether `70` flags it closed.
    pub closed: bool,
    /// Its vertices in µm, Y down from the top-left corner.
    pub points: Vec<PointUm>,
}

/// What a DXF holds.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct ReadDxf {
    /// `$ACADVER`.
    pub version: String,
    /// `$EXTMIN` and `$EXTMAX` in µm.
    pub extents: [(i64, i64); 2],
    /// The layer table: name and colour.
    pub layers: Vec<(String, i64)>,
    /// The polylines in file order.
    pub polylines: Vec<ReadPolyline>,
}

/// A number of three decimals in µm.
fn um(value: &str) -> i64 {
    let (whole, frac) = value.split_once('.').expect("three decimals");
    assert_eq!(frac.len(), 3, "{value}");
    let negative = whole.starts_with('-');
    let n =
        whole.trim_start_matches('-').parse::<i64>().unwrap() * 1000 + frac.parse::<i64>().unwrap();
    if negative { -n } else { n }
}

/// The DXF `text`; panics on what `write_dxf` never writes, so a writer change shows here.
pub fn read_dxf(text: &str) -> ReadDxf {
    assert!(text.ends_with("  0\r\nEOF\r\n"), "ends with EOF");
    let lines: Vec<&str> = text.split("\r\n").collect();
    let pairs: Vec<(i64, &str)> = lines
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (c[0].trim().parse().unwrap(), c[1]))
        .collect();
    let mut out = ReadDxf::default();
    let height = |out: &ReadDxf| out.extents[1].1;
    let mut i = 0;
    let mut header: Option<&str> = None;
    while i < pairs.len() {
        let (code, value) = pairs[i];
        match (code, value) {
            (9, name) => header = Some(name),
            (1, v) if header == Some("$ACADVER") => v.clone_into(&mut out.version),
            (10, x) if header == Some("$EXTMIN") || header == Some("$EXTMAX") => {
                let at = usize::from(header == Some("$EXTMAX"));
                out.extents[at] = (um(x), um(pairs[i + 1].1));
                i += 2;
            }
            (0, "LAYER") => {
                let name = pairs[i + 1].1.to_owned();
                let colour = pairs[i + 3].1.parse().unwrap();
                out.layers.push((name, colour));
                i += 4;
            }
            (0, "POLYLINE") => {
                header = None;
                let layer = pairs[i + 1].1.to_owned();
                assert_eq!(pairs[i + 2], (66, "1"));
                let closed = pairs[i + 3].1 == "1";
                i += 7;
                let mut points = Vec::new();
                while pairs[i] == (0, "VERTEX") {
                    assert_eq!(pairs[i + 1].1, layer);
                    let (x, y) = (um(pairs[i + 2].1), um(pairs[i + 3].1));
                    points.push(PointUm::new(x, height(&out) - y));
                    i += 5;
                }
                assert_eq!(pairs[i], (0, "SEQEND"));
                out.polylines.push(ReadPolyline {
                    layer,
                    closed,
                    points,
                });
            }
            _ => {}
        }
        i += 1;
    }
    out
}
