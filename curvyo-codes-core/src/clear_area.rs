//! The logo clear area: which modules are knocked out for a logo, and how many the error
//! correction can pay for (ADR 0091 §5).

use crate::grid::ModuleGrid;

/// The clear area a maker asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearArea {
    /// The corner rounding in percent (0 to 100): the corner radius as a share of half the side;
    /// 0 is a square, 100 a circle.
    pub rounding: u32,
    /// The size in percent of the symbol width (without the quiet zone).
    pub size: u32,
    /// The margin around the shape, in modules.
    pub margin: u32,
}

/// The largest share of the correctable codewords the clear area may use, in modules per
/// codeword: 0.4 x 8 bits (ADR 0091 §5, measured against the decoder with a 30 % margin).
const BUDGET_PER_CODEWORD: f64 = 3.2;

/// The most modules the clear area of `grid` may clear.
#[must_use]
pub fn budget(grid: &ModuleGrid) -> usize {
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    let most = (grid.correctable() as f64 * BUDGET_PER_CODEWORD).floor() as usize;
    most
}

/// Whether the module at `(x, y)` lies inside the area: its centre inside the rounded square grown by the
/// margin, measured from the middle of the symbol, so the area is symmetric.
fn inside(width: usize, area: ClearArea, x: usize, y: usize) -> bool {
    #[allow(clippy::cast_precision_loss)]
    let (w, x, y) = (width as f64, x as f64, y as f64);
    let (dx, dy) = ((x + 0.5 - w / 2.0).abs(), (y + 0.5 - w / 2.0).abs());
    let side = f64::from(area.size) / 100.0 * w;
    let half = side / 2.0 + f64::from(area.margin);
    let radius = f64::from(area.rounding.min(100)) / 100.0 * half;
    let eps = 1e-9;
    let (qx, qy) = (
        (dx - (half - radius)).max(0.0),
        (dy - (half - radius)).max(0.0),
    );
    dx <= half + eps && dy <= half + eps && qx * qx + qy * qy <= radius * radius + eps
}

/// The top-left module of the 5 x 5 alignment pattern in the very middle of the symbol, when
/// there is one (some versions from 7 up): all 25 modules are function modules in the
/// dark-light-dark ring layout.
fn centre_alignment(grid: &ModuleGrid) -> Option<(usize, usize)> {
    let width = grid.width();
    if width.is_multiple_of(2) || width < 25 {
        return None;
    }
    let middle = width / 2;
    let origin = (middle - 2, middle - 2);
    let fits = (0..25).all(|at| {
        let (dx, dy) = (at % 5_usize, at / 5);
        let ring = dx.abs_diff(2).max(dy.abs_diff(2));
        let (x, y) = (origin.0 + dx, origin.1 + dy);
        grid.is_function(x, y) && grid.is_dark(x, y) == (ring != 1)
    });
    fits.then_some(origin)
}

/// The modules the clear area knocks out: row by row, `true` where cleared. Data and
/// error-correction modules inside the area are cleared; the centre alignment pattern goes with
/// them when its whole 5 x 5 block lies inside the area (the logo sits in the middle). Every
/// other function pattern is never cleared.
#[must_use]
pub fn cleared(grid: &ModuleGrid, area: ClearArea) -> Vec<bool> {
    let width = grid.width();
    let mut out: Vec<bool> = (0..width * width)
        .map(|at| {
            let (x, y) = (at % width, at / width);
            !grid.is_function(x, y) && inside(width, area, x, y)
        })
        .collect();
    if let Some((ox, oy)) = centre_alignment(grid) {
        let whole = (0..25).all(|at| inside(width, area, ox + at % 5, oy + at / 5));
        if whole {
            for at in 0..25 {
                out[(oy + at / 5) * width + ox + at % 5] = true;
            }
        }
    }
    out
}

/// How many data and error-correction modules the clear area clears: what the budget pays for.
/// The alignment pattern [`cleared`] may add holds no codeword and is not counted.
#[must_use]
pub fn count(grid: &ModuleGrid, area: ClearArea) -> usize {
    let width = grid.width();
    (0..width * width)
        .filter(|&at| {
            !grid.is_function(at % width, at / width) && inside(width, area, at % width, at / width)
        })
        .count()
}

/// The smallest size the Size row takes, in percent.
pub const MIN_SIZE: u32 = 5;

/// `area` limited to the budget: the size shrinks first (down to [`MIN_SIZE`]), then the margin.
/// `None` when the area already fits.
#[must_use]
pub fn limited(grid: &ModuleGrid, area: ClearArea) -> Option<ClearArea> {
    let budget = budget(grid);
    if count(grid, area) <= budget {
        return None;
    }
    let mut size = area.size;
    while size > MIN_SIZE {
        size -= 1;
        let tried = ClearArea { size, ..area };
        if count(grid, tried) <= budget {
            return Some(tried);
        }
    }
    let mut margin = area.margin;
    while margin > 0 {
        margin -= 1;
        let tried = ClearArea {
            size: MIN_SIZE,
            margin,
            ..area
        };
        if count(grid, tried) <= budget {
            return Some(tried);
        }
    }
    Some(ClearArea {
        size: MIN_SIZE,
        margin: 0,
        ..area
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qr::{EcLevel, encode};

    fn area(rounding: u32, size: u32, margin: u32) -> ClearArea {
        ClearArea {
            rounding,
            size,
            margin,
        }
    }

    #[test]
    fn the_area_is_symmetric_and_never_touches_a_function_module_but_the_centre_pattern() {
        let grid = encode(
            "https://example.com/a/longer/path/to/fill/version/five",
            EcLevel::H,
        )
        .unwrap();
        for shape in [0, 50, 100] {
            let cleared = cleared(&grid, area(shape, 20, 1));
            let n = grid.width();
            assert!(cleared.iter().any(|&c| c));
            for y in 0..n {
                for x in 0..n {
                    let at = cleared[y * n + x];
                    let centre = x.abs_diff(n / 2) <= 2 && y.abs_diff(n / 2) <= 2;
                    assert!(!(at && grid.is_function(x, y)) || centre);
                    // cleared modules are symmetric where both mirror images are non-function
                    if !grid.is_function(n - 1 - x, y) {
                        assert_eq!(at, cleared[y * n + n - 1 - x], "{shape} {x} {y}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_bigger_request_is_limited_to_the_budget() {
        let grid = encode("Hello", EcLevel::M).unwrap();
        let asked = area(100, 35, 2);
        let limited = limited(&grid, asked).expect("35 % at version 1 is over budget");
        assert!(limited.size < 35 || limited.margin < 2);
        assert!(count(&grid, limited) <= budget(&grid));
        assert_eq!(super::limited(&grid, limited), None, "a limited area stays");
        let small = area(100, 5, 0);
        assert_eq!(super::limited(&grid, small), None);
    }

    #[test]
    fn the_budget_is_a_share_of_the_correctable_codewords() {
        let grid = encode("Hello", EcLevel::M).unwrap();
        // version 1 at M: 10 error-correction codewords, 4 correctable (2 are held back for
        // detection): 0.4 x 8 x 4 = 12.8, rounded down
        assert_eq!(budget(&grid), 12);
    }

    fn long_text(version_hint: usize) -> String {
        "0123456789".repeat(version_hint)
    }

    /// A symbol with a centre alignment pattern (version 7 or more).
    fn big() -> ModuleGrid {
        (1..40)
            .map(|n| encode(&long_text(n * 3), EcLevel::H).unwrap())
            .find(|g| centre_alignment(g).is_some())
            .expect("a version with a centre pattern")
    }

    fn block_cleared(grid: &ModuleGrid, area: ClearArea) -> usize {
        let (ox, oy) = centre_alignment(grid).unwrap();
        let cleared = cleared(grid, area);
        (0..25)
            .filter(|at| cleared[(oy + at / 5) * grid.width() + ox + at % 5])
            .count()
    }

    #[test]
    fn the_centre_alignment_pattern_is_cleared_when_its_block_fits() {
        let grid = big();
        assert!(grid.version() >= 7);
        for shape in [0, 50, 100] {
            assert_eq!(block_cleared(&grid, area(shape, 29, 0)), 25, "{shape}");
        }
    }

    #[test]
    fn the_centre_alignment_pattern_stays_when_its_block_does_not_fit() {
        let grid = big();
        assert_eq!(block_cleared(&grid, area(100, 5, 0)), 0);
        assert_eq!(block_cleared(&grid, area(0, 5, 0)), 0);
    }

    #[test]
    fn the_centre_pattern_costs_no_budget_and_other_function_modules_stay() {
        let grid = big();
        let asked = area(100, 29, 0);
        let cleared = cleared(&grid, asked);
        let width = grid.width();
        let (ox, oy) = centre_alignment(&grid).unwrap();
        let data = (0..width * width)
            .filter(|&at| cleared[at] && !grid.is_function(at % width, at / width))
            .count();
        assert_eq!(count(&grid, asked), data);
        for (at, &is_cleared) in cleared.iter().enumerate() {
            let (x, y) = (at % width, at / width);
            let centre = (ox..ox + 5).contains(&x) && (oy..oy + 5).contains(&y);
            assert!(!(is_cleared && grid.is_function(x, y)) || centre);
        }
    }

    #[test]
    fn versions_below_seven_have_no_centre_pattern() {
        for text in [
            "Hello",
            "https://example.com/a/longer/path/to/fill/version/five",
        ] {
            let grid = encode(text, EcLevel::H).unwrap();
            assert!(grid.version() < 7);
            assert!(centre_alignment(&grid).is_none());
            let all = cleared(&grid, area(0, 40, 0));
            assert!(
                (0..all.len())
                    .all(|at| !all[at] || !grid.is_function(at % grid.width(), at / grid.width()))
            );
        }
    }

    #[test]
    fn rounding_zero_clears_the_whole_square_block() {
        let grid = encode(
            "https://example.com/a/longer/path/to/fill/version/five",
            EcLevel::H,
        )
        .unwrap();
        let n = grid.width();
        let square = cleared(&grid, area(0, 20, 1));
        let cells: Vec<(usize, usize)> = (0..n * n)
            .filter(|&at| square[at])
            .map(|at| (at % n, at / n))
            .collect();
        let (x0, x1) = (
            cells.iter().map(|c| c.0).min().unwrap(),
            cells.iter().map(|c| c.0).max().unwrap(),
        );
        let (y0, y1) = (
            cells.iter().map(|c| c.1).min().unwrap(),
            cells.iter().map(|c| c.1).max().unwrap(),
        );
        for y in y0..=y1 {
            for x in x0..=x1 {
                assert!(
                    square[y * n + x] || grid.is_function(x, y),
                    "module {x},{y} missing in the block"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::cast_precision_loss)]
    fn rounding_one_hundred_is_the_old_circle() {
        let grid = encode(&long_text(12), EcLevel::H).unwrap();
        let w = grid.width();
        for (size, margin) in [(10, 0), (20, 1), (35, 2)] {
            let asked = area(100, size, margin);
            let (half, wf) = (
                f64::from(size) / 200.0 * w as f64 + f64::from(margin),
                w as f64,
            );
            let old: usize = (0..w * w)
                .filter(|&at| {
                    let (dx, dy) = (
                        ((at % w) as f64 + 0.5 - wf / 2.0).abs(),
                        ((at / w) as f64 + 0.5 - wf / 2.0).abs(),
                    );
                    !grid.is_function(at % w, at / w) && dx * dx + dy * dy <= half * half + 1e-9
                })
                .count();
            assert_eq!(count(&grid, asked), old, "size {size} margin {margin}");
        }
    }

    #[test]
    fn the_cleared_set_only_shrinks_as_rounding_rises() {
        for text in ["Hello", &long_text(12), &long_text(40)] {
            let grid = encode(text, EcLevel::H).unwrap();
            for (size, margin) in [(15, 0), (25, 2)] {
                let mut before = cleared(&grid, area(0, size, margin));
                for rounding in 1..=100 {
                    let now = cleared(&grid, area(rounding, size, margin));
                    assert!(
                        now.iter().zip(&before).all(|(n, b)| !n || *b),
                        "rounding {rounding} gained a module"
                    );
                    before = now;
                }
            }
        }
    }

    #[test]
    fn a_lower_rounding_can_raise_the_count_over_the_budget_and_is_limited() {
        let grid = encode("Hello", EcLevel::M).unwrap();
        let budget = budget(&grid);
        let round = area(100, 30, 0);
        let square = area(0, 30, 0);
        assert!(count(&grid, square) > count(&grid, round));
        let fitted = limited(&grid, round).unwrap_or(round);
        assert!(count(&grid, fitted) <= budget);
        let squared = ClearArea {
            rounding: 0,
            ..fitted
        };
        if count(&grid, squared) > budget {
            let again = limited(&grid, squared).expect("limited");
            assert!(again.size < squared.size);
            assert!(count(&grid, again) <= budget);
        }
    }
}
