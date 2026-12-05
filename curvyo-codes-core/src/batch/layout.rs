//! The grid of a series: where each cell is and how far the whole series reaches (ADR 0111 decision 9).

use super::settings::{AUTOMATIC_GAP_MM, LayoutSettings, SizeRule};

/// The space between a symbol's quiet zone and its label, in mm (**Proposal**).
pub const LABEL_GAP_MM: f64 = 1.0;

/// The side of a symbol of `version` with its drawn quiet zone, in mm.
#[must_use]
pub fn symbol_side(version: u8, module_mm: f64, quiet: u32) -> f64 {
    (f64::from(version) * 4.0 + 17.0 + 2.0 * f64::from(quiet)) * module_mm
}

/// What the layout needs to know about the rows.
#[derive(Debug, Clone, Copy)]
pub struct LayoutInput<'a> {
    /// The maker's grid settings.
    pub layout: LayoutSettings,
    /// Largest version or each its own.
    pub size: SizeRule,
    /// The smallest version of each row by index; 0 for a row that cannot be encoded.
    pub versions: &'a [u8],
    /// The module size, the truth in a series.
    pub module_mm: f64,
    /// The quiet zone in modules.
    pub quiet: u32,
    /// The label's size in mm; `None` without a label.
    pub label_mm: Option<f64>,
}

/// The cells of a series.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The cells of one row of the grid.
    pub columns: u32,
    /// The rows of the grid: the count over the columns, rounded up.
    pub rows: u32,
    /// The distance between two cell centres, in x and in y.
    pub pitch: (f64, f64),
    /// The version every symbol has under Largest; the largest of the rows under Own.
    pub largest: u8,
    count: u32,
    module_mm: f64,
    quiet: u32,
    own: Vec<u8>,
    label_mm: Option<f64>,
}

impl Plan {
    /// The plan for `input`; `label_width` is the width of the label text of the row at an index, in mm.
    #[must_use]
    pub fn new(input: &LayoutInput<'_>, label_width: &dyn Fn(u32) -> f64) -> Self {
        let count = u32::try_from(input.versions.len()).unwrap_or(u32::MAX);
        let largest = input.versions.iter().copied().max().unwrap_or(0).max(1);
        let columns = input.layout.columns.clamp(1, count.max(1));
        let mut plan = Self {
            columns: input.layout.columns.max(1),
            rows: count.div_ceil(columns),
            pitch: (0.0, 0.0),
            largest,
            count,
            module_mm: input.module_mm,
            quiet: input.quiet,
            own: if input.size == SizeRule::Own {
                input.versions.to_vec()
            } else {
                Vec::new()
            },
            label_mm: input.label_mm,
        };
        plan.rows = count.div_ceil(plan.columns);
        let side = symbol_side(largest, input.module_mm, input.quiet);
        let tall = side + plan.label_band();
        let wide = (0..count).fold(side, |wide, i| wide.max(label_width(i)));
        plan.pitch = (
            input.layout.pitch_x.unwrap_or(wide + AUTOMATIC_GAP_MM),
            input.layout.pitch_y.unwrap_or(tall + AUTOMATIC_GAP_MM),
        );
        plan
    }

    fn label_band(&self) -> f64 {
        self.label_mm.map_or(0.0, |size| LABEL_GAP_MM + size)
    }

    /// The number of cells.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// The version the symbol of the row at `index` is drawn at.
    #[must_use]
    pub fn version(&self, index: u32) -> u8 {
        match self.own.get(index as usize) {
            Some(&version) if version > 0 => version,
            _ => self.largest,
        }
    }

    /// The side of the cell of the row at `index`: the symbol with its quiet zone.
    #[must_use]
    pub fn side(&self, index: u32) -> f64 {
        symbol_side(self.version(index), self.module_mm, self.quiet)
    }

    /// The centre of the symbol of the row at `index`, frame-local: cell 0 is on the origin.
    #[must_use]
    pub fn centre(&self, index: u32) -> (f64, f64) {
        let column = f64::from(index % self.columns);
        let row = f64::from(index / self.columns);
        (column * self.pitch.0, row * self.pitch.1)
    }

    /// The centre line of the label of the row at `index`.
    #[must_use]
    pub fn label_centre(&self, index: u32) -> Option<(f64, f64)> {
        let size = self.label_mm?;
        let (x, y) = self.centre(index);
        Some((x, y + self.side(index) / 2.0 + LABEL_GAP_MM + size / 2.0))
    }

    /// The box of every cell and label: `[x0, y0, x1, y1]`, frame-local, in mm.
    #[must_use]
    pub fn extent(&self, label_width: &dyn Fn(u32) -> f64) -> [f64; 4] {
        let mut extent = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for index in 0..self.count {
            let (x, y) = self.centre(index);
            let half = self.side(index) / 2.0;
            let label_half = if self.label_mm.is_some() {
                label_width(index) / 2.0
            } else {
                0.0
            };
            let reach = half.max(label_half);
            extent[0] = extent[0].min(x - reach);
            extent[1] = extent[1].min(y - half);
            extent[2] = extent[2].max(x + reach);
            extent[3] = extent[3].max(y + half + self.label_band());
        }
        if self.count == 0 {
            return [0.0; 4];
        }
        extent
    }

    /// How many cells of `cell` mm at `pitch` mm fit along `room` mm.
    fn cells_along(room: f64, cell: f64, pitch: f64) -> u32 {
        if cell > room {
            return 0;
        }
        let more = ((room - cell) / pitch).floor().clamp(0.0, 1e6);
        // invariant: clamped to 0..=1e6, so it is a whole number that fits a u32.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let more = more as u32;
        1 + more
    }

    /// How many cells fit a work area of `width` by `height` mm, counted from the first cell, row by row.
    #[must_use]
    pub fn fit(&self, width: f64, height: f64, label_width: &dyn Fn(u32) -> f64) -> u32 {
        let extent = self.extent(label_width);
        let cell_w = extent[2] - extent[0];
        if cell_w <= width && extent[3] - extent[1] <= height {
            return self.count;
        }
        // One cell is the box of the first row's cell; columns that fit are counted by the pitch.
        let first_w = (self.side(0)).max(label_width(0));
        let first_h = self.side(0) + self.label_band();
        let across = Self::cells_along(width, first_w, self.pitch.0);
        let down = Self::cells_along(height, first_h, self.pitch.1);
        (across.min(self.columns) * down).min(self.count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(versions: &[u8], size: SizeRule, columns: u32) -> LayoutInput<'_> {
        LayoutInput {
            layout: LayoutSettings {
                columns,
                pitch_x: None,
                pitch_y: None,
            },
            size,
            versions,
            module_mm: 1.0,
            quiet: 4,
            label_mm: None,
        }
    }

    #[test]
    fn cells_run_row_by_row_from_the_origin() {
        let v = [1, 1, 1, 1, 1];
        let plan = Plan::new(&input(&v, SizeRule::Largest, 2), &|_| 0.0);
        assert_eq!((plan.columns, plan.rows), (2, 3));
        // version 1: 21 modules and 8 quiet = 29 mm, pitch 29 + 5.
        assert_eq!(plan.pitch, (34.0, 34.0));
        assert_eq!(plan.centre(0), (0.0, 0.0));
        assert_eq!(plan.centre(3), (34.0, 34.0));
        assert_eq!(plan.centre(4), (0.0, 68.0));
        assert_eq!(plan.extent(&|_| 0.0), [-14.5, -14.5, 48.5, 82.5]);
    }

    #[test]
    fn largest_and_own_versions() {
        let v = [1, 3, 0];
        let largest = Plan::new(&input(&v, SizeRule::Largest, 3), &|_| 0.0);
        assert_eq!((largest.version(0), largest.version(2)), (3, 3));
        let own = Plan::new(&input(&v, SizeRule::Own, 3), &|_| 0.0);
        assert_eq!((own.version(0), own.version(1), own.version(2)), (1, 3, 3));
        assert!(own.side(0) < own.side(1));
    }

    #[test]
    fn a_label_adds_height_and_a_wide_label_adds_width() {
        let v = [1, 1];
        let mut i = input(&v, SizeRule::Largest, 2);
        i.label_mm = Some(3.0);
        let plan = Plan::new(&i, &|_| 40.0);
        assert_eq!(plan.pitch, (45.0, 29.0 + 4.0 + 5.0));
        assert_eq!(plan.label_centre(0), Some((0.0, 14.5 + 1.0 + 1.5)));
        let e = plan.extent(&|_| 40.0);
        assert_eq!((e[0], e[3]), (-20.0, 14.5 + 4.0));
    }

    #[test]
    fn fit_counts_what_the_page_holds() {
        let v = vec![1; 500];
        let plan = Plan::new(&input(&v, SizeRule::Largest, 10), &|_| 0.0);
        // 29 mm cells on a 34 mm pitch: 297 mm holds 8 across, 210 mm holds 6 down.
        assert_eq!(plan.fit(297.0, 210.0, &|_| 0.0), 8 * 6);
        assert_eq!(plan.fit(10_000.0, 10_000.0, &|_| 0.0), 500);
    }
}
