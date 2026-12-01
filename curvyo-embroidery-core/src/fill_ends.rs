//! Where a fill begins and ends with Travel off (`specs/0160-embroidery` criteria 108, 109,
//! `adrs.md` EM29, finding 3): its runs as sewn or reversed, and a row fill's also with each row
//! sewn the other way, whichever puts the first needle point nearest Start and the last nearest
//! End.

/// The points a fill's needle aims to begin and end at, in page mm (`None` is Automatic), and
/// whether it travels.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct FillTargets {
    /// Where the first needle point goes.
    pub(crate) start: Option<kurbo::Point>,
    /// Where the last needle point goes.
    pub(crate) end: Option<kurbo::Point>,
    /// The operation's Travel switch (criterion 110): a Tatami, Guided, Circular or Gradient
    /// fill is planned with travel, which meets Start and End itself.
    pub(crate) travel: bool,
}

impl FillTargets {
    /// Whether both are Automatic.
    pub(crate) const fn is_automatic(self) -> bool {
        self.start.is_none() && self.end.is_none()
    }
}

/// How far `runs` begin from `start` and end from `end`, each counted when set.
fn miss(runs: &[Vec<kurbo::Point>], start: Option<kurbo::Point>, end: Option<kurbo::Point>) -> f64 {
    let first = runs.iter().find_map(|r| r.first().copied());
    let last = runs.iter().rev().find_map(|r| r.last().copied());
    let gap = |p: Option<kurbo::Point>, q: Option<kurbo::Point>| match (p, q) {
        (Some(p), Some(q)) => p.distance(q),
        _ => 0.0,
    };
    gap(first, start) + gap(last, end)
}

/// `runs` in the opposite order, each run reversed.
pub(crate) fn reversed(runs: &[Vec<kurbo::Point>]) -> Vec<Vec<kurbo::Point>> {
    runs.iter()
        .rev()
        .map(|r| r.iter().rev().copied().collect())
        .collect()
}

/// `run` with each row sewn the other way, the rows in the same order: a row is a stretch of
/// steps that go the same way along `axis`; the point a turn starts from begins the next row.
fn rows_flipped(run: &[kurbo::Point], axis: kurbo::Vec2) -> Vec<kurbo::Point> {
    let mut rows: Vec<Vec<kurbo::Point>> = Vec::new();
    let mut way = 0_i8;
    for (k, &p) in run.iter().enumerate() {
        if k == 0 {
            rows.push(vec![p]);
            continue;
        }
        let along = (p - run[k - 1]).dot(axis);
        let sign = if along > 1e-6 {
            1
        } else if along < -1e-6 {
            -1
        } else {
            0
        };
        let turns = sign != 0 && way != 0 && sign != way;
        if sign != 0 {
            way = sign;
        }
        if turns && let Some(from) = rows.last_mut().and_then(Vec::pop) {
            rows.push(vec![from, p]);
        } else if let Some(row) = rows.last_mut() {
            row.push(p);
        }
    }
    rows.into_iter()
        .flat_map(|row| row.into_iter().rev())
        .collect()
}

/// `runs` as sewn or reversed, and for a row fill along `axis` also with every row flipped,
/// whichever meets `start` and `end` best, Start counted twice (where both cannot be met, the
/// fill begins at Start); the first on a tie.
pub(crate) fn toward(
    runs: Vec<Vec<kurbo::Point>>,
    start: Option<kurbo::Point>,
    end: Option<kurbo::Point>,
    axis: Option<kurbo::Vec2>,
) -> Vec<Vec<kurbo::Point>> {
    if start.is_none() && end.is_none() {
        return runs;
    }
    let mut candidates = vec![reversed(&runs)];
    if let Some(axis) = axis {
        let flipped: Vec<Vec<kurbo::Point>> = runs.iter().map(|r| rows_flipped(r, axis)).collect();
        candidates.push(reversed(&flipped));
        candidates.push(flipped);
    }
    let score = |r: &[Vec<kurbo::Point>]| miss(r, start, end) + miss(r, start, None);
    let mut best = runs;
    let mut best_score = score(&best);
    for c in candidates {
        let m = score(&c);
        if m + 1e-9 < best_score {
            (best, best_score) = (c, m);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> kurbo::Point {
        kurbo::Point::new(x, y)
    }

    #[test]
    fn a_fill_turns_to_begin_at_start_and_stays_on_a_tie() {
        let runs = vec![
            vec![p(0.0, 0.0), p(10.0, 0.0)],
            vec![p(10.0, 5.0), p(0.0, 5.0)],
        ];
        let back = toward(runs.clone(), Some(p(0.0, 5.0)), None, None);
        assert_eq!(back[0][0], p(0.0, 5.0));
        assert_eq!(back[1][1], p(0.0, 0.0));
        assert_eq!(toward(runs.clone(), None, Some(p(0.0, 5.0)), None), runs);
        assert_eq!(toward(runs.clone(), None, None, None), runs);
    }

    #[test]
    fn a_row_fill_flips_its_rows_in_place_to_end_on_the_other_side() {
        // Two rows left to right, then right to left, as one snake.
        let run = vec![
            p(0.0, 0.0),
            p(5.0, 0.0),
            p(10.0, 0.0),
            p(10.0, 1.0),
            p(0.0, 1.0),
        ];
        let flipped = rows_flipped(&run, kurbo::Vec2::new(1.0, 0.0));
        assert_eq!(
            flipped,
            vec![
                p(10.0, 0.0),
                p(5.0, 0.0),
                p(0.0, 0.0),
                p(0.0, 1.0),
                p(10.0, 1.0)
            ]
        );
    }
}
