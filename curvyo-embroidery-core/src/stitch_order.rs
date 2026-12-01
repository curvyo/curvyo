//! The order an operation's items are sewn in when it is not Nearest (`specs/0160-embroidery`
//! criterion 109, `adrs.md` EM30): Drawing order by the layers, Right to left and Left to right
//! by the items' bounding boxes, ties top first.

use std::cmp::Ordering;

use crate::plan::ItemStitches;
use crate::sewing_order::Order;

/// The bounding box of an item's needle points in the DST frame (Y up): left, right, top.
fn reach(stitches: &ItemStitches) -> Option<(i32, i32, i32)> {
    let mut points = stitches.runs.iter().flatten();
    let first = points.next()?;
    let mut out = (first.x.get(), first.x.get(), first.y.get());
    for p in points {
        out = (
            out.0.min(p.x.get()),
            out.1.max(p.x.get()),
            out.2.max(p.y.get()),
        );
    }
    Some(out)
}

/// The indices of `items` (stacking order and stitches) in the sewing order of `order`; `None`
/// for Nearest, whose order follows the head. Items that sew nothing come last.
#[must_use]
pub(crate) fn sorted(order: Order, items: &[(u32, &ItemStitches)]) -> Option<Vec<usize>> {
    if order == Order::Nearest {
        return None;
    }
    let reaches: Vec<_> = items.iter().map(|(_, s)| reach(s)).collect();
    let mut indices: Vec<usize> = (0..items.len()).collect();
    indices.sort_by(|&a, &b| match (reaches[a], reaches[b]) {
        (None, None) => a.cmp(&b),
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(ra), Some(rb)) => {
            let by = match order {
                Order::Drawing => items[a].0.cmp(&items[b].0),
                Order::RightToLeft => rb.1.cmp(&ra.1),
                Order::LeftToRight | Order::Nearest => ra.0.cmp(&rb.0),
            };
            // Ties top first (Y up), then as listed.
            by.then(rb.2.cmp(&ra.2)).then(a.cmp(&b))
        }
    });
    Some(indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stitch::StitchPoint;

    fn at(x: i32, y: i32) -> ItemStitches {
        ItemStitches {
            runs: vec![vec![StitchPoint::new(x, y), StitchPoint::new(x + 10, y)]],
            ..ItemStitches::default()
        }
    }

    #[test]
    fn right_to_left_sorts_by_the_right_edge_and_ties_go_top_first() {
        let (a, b, c, d) = (at(0, 0), at(100, 0), at(50, 0), at(100, 30));
        let items = [(3, &a), (2, &b), (1, &c), (0, &d)];
        assert_eq!(sorted(Order::RightToLeft, &items), Some(vec![3, 1, 2, 0]));
        assert_eq!(sorted(Order::LeftToRight, &items), Some(vec![0, 2, 3, 1]));
        assert_eq!(sorted(Order::Drawing, &items), Some(vec![3, 2, 1, 0]));
        assert_eq!(sorted(Order::Nearest, &items), None);
    }
}
