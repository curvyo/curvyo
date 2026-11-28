//! Where Add page puts a new page so that no page's pasteboard extras (a plotter's mat sheet, an
//! embroidery hoop's frame with its tab) come closer to another page's than the page gap
//! (browser check 2026-11-28, UX unify 2.2): the gap is measured between drawn extents.

use curvyo_document_core::{Document, Page, PageContents, Vec2};

use super::Session;

/// The layout tolerance, mm (as ADR 0051 §2).
const EPS: f64 = 1e-9;

/// How far a page's drawing reaches past its frame on each side, mm; zero for a page that draws
/// nothing outside.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::session) struct Reach {
    pub(in crate::session) left: f64,
    pub(in crate::session) top: f64,
    pub(in crate::session) right: f64,
    pub(in crate::session) bottom: f64,
}

/// A drawn extent as its four edges, mm.
#[derive(Debug, Clone, Copy)]
struct Extent {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Extent {
    fn of(page: &Page, by: Vec2, reach: Reach) -> Self {
        let (x, y) = (page.origin.x + by.x, page.origin.y + by.y);
        Self {
            x0: x - reach.left,
            y0: y - reach.top,
            x1: x + page.size.width.as_mm() + reach.right,
            y1: y + page.size.height.as_mm() + reach.bottom,
        }
    }

    /// The distance between the two extents; negative overlap counts as 0.
    fn distance(self, other: Self) -> f64 {
        let dx = (self.x0 - other.x1).max(other.x0 - self.x1).max(0.0);
        let dy = (self.y0 - other.y1).max(other.y0 - self.y1).max(0.0);
        dx.hypot(dy)
    }
}

/// The gap Add page leaves after `page`: `max(20 mm, 10 % of its larger side)` (`specs/0059`
/// Frage 2 A, the document's page gap).
fn gap(page: &Page) -> f64 {
    20.0_f64.max(0.1 * page.size.width.as_mm().max(page.size.height.as_mm()))
}

/// Whether the drawn extent of `new` moved by `by` keeps each other page's gap from that page's
/// drawn extent.
fn free(others: &[(Page, Reach)], new: &Page, by: Vec2, reach: Reach) -> bool {
    let mine = Extent::of(new, by, reach);
    others.iter().all(|(page, other)| {
        mine.distance(Extent::of(page, Vec2::new(0.0, 0.0), *other)) >= gap(page) - EPS
    })
}

/// The shift that keeps the drawn extent of `new` at least each other page's gap from that
/// page's drawn extent, without ever landing on a page (`specs/0109` criterion 29): first
/// rightwards past the pages it sits right of, and when that place is crowded too, the next free
/// slot, the start of a new row below the lowest drawn extent. Zero when nothing reaches past its
/// frame, so plain pages keep the place Add page gave them.
pub(in crate::session) fn clearance(others: &[(Page, Reach)], new: &Page, reach: Reach) -> Vec2 {
    let mut by = Vec2::new(0.0, 0.0);
    if free(others, new, by, reach) {
        return by;
    }
    for _ in 0..=others.len() {
        let mut moved = false;
        for (page, other) in others {
            let mine = Extent::of(new, by, reach);
            let theirs = Extent::of(page, Vec2::new(0.0, 0.0), *other);
            let gap = gap(page);
            let right_of = new.origin.x + by.x >= page.origin.x + page.size.width.as_mm() - EPS;
            if right_of && mine.distance(theirs) < gap - EPS {
                by.x += theirs.x1 + gap - mine.x0;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    if free(others, new, by, reach) {
        return by;
    }
    // The next free slot: the new row's left is the pages' left frame edge, its top the lowest
    // drawn extent's bottom plus that page's gap and the new page's own top band.
    let (mut left, mut top) = (f64::INFINITY, f64::NEG_INFINITY);
    for (page, other) in others {
        left = left.min(page.origin.x);
        top = top.max(Extent::of(page, Vec2::new(0.0, 0.0), *other).y1 + gap(page));
    }
    Vec2::new(left - new.origin.x, top + reach.top - new.origin.y)
}

impl Session {
    /// How far page `page` draws past its frame: the active mat's sheet on a plotter page, the
    /// hoop frame on an embroidery page, nothing elsewhere.
    pub(in crate::session) fn page_reach(&self, page: &Page) -> Reach {
        let Some(m) = page
            .kind
            .manufacturing()
            .and_then(|id| self.document.manufacturing(id))
            .filter(|m| self.process_enabled(&m.process))
        else {
            return Reach::default();
        };
        if let Some(mat) = super::plotter::plotter_page(&m).and_then(|p| p.active_mat()) {
            return super::plotter::draw::mat_reach(mat.size, page);
        }
        super::embroidery::embroidery_page(&m).map_or_else(Reach::default, |e| {
            super::embroidery::draw::hoop_reach(e.hoop.size, page)
        })
    }

    /// Moves the page `id` that Add page has just written in `d` clear of the other pages'
    /// extras and theirs of its own, inside the same step. Nothing moves when nothing reaches.
    pub(in crate::session) fn clear_new_page(&self, d: &Document, id: &str) {
        let pages = d.pages();
        let Some(new) = pages.iter().find(|p| p.id == id) else {
            return;
        };
        let others: Vec<(Page, Reach)> = pages
            .iter()
            .filter(|p| p.id != id)
            .map(|p| (p.clone(), self.page_reach(p)))
            .collect();
        let by = clearance(&others, new, self.page_reach(new));
        if by.x.abs() > EPS || by.y.abs() > EPS {
            // invariant: a finite shift of a live page with no objects carried cannot be refused.
            let _ = d.move_page(id, by, &PageContents::new());
        }
    }
}

#[cfg(test)]
mod tests {
    use curvyo_document_core::Point;

    use super::*;

    fn page(x: f64, w: f64) -> Page {
        let mut p = Session::new(98_501).active_page();
        p.origin = Point::new(x, 0.0);
        p.size = curvyo_document_core::DocumentSize::from_mm(w, 100.0);
        p
    }

    #[test]
    fn plain_pages_keep_their_place_and_extras_widen_the_gap_between_drawn_extents() {
        let left = page(0.0, 100.0);
        let new = page(120.0, 100.0);
        let none = Reach::default();
        assert_eq!(
            clearance(&[(left.clone(), none)], &new, none),
            Vec2::new(0.0, 0.0)
        );
        let hoop = Reach {
            left: 36.0,
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
        };
        // The neighbour's right band (20) and the new page's left band and tab (36) both count.
        let by = clearance(&[(left, hoop)], &new, hoop);
        assert!((by.x - (20.0 + 36.0)).abs() < 1e-9, "{by:?}");
        assert!(by.y.abs() < 1e-9);
    }

    /// The browser check: a laser page, then an embroidery page, then a plotter page; no drawn
    /// hoop or mat comes within the page gap of a neighbour's drawn extent.
    #[test]
    fn add_page_keeps_the_hoop_and_the_mat_clear_of_the_neighbours() {
        let mut s = Session::new(98_502);
        s.add_page_of_kind("curvyo.laser", None).unwrap();
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        s.add_page_of_kind("curvyo.cutter", None).unwrap();
        let steps = s.undo_len();
        s.add_page_of_kind("drawing", None).unwrap();
        assert_eq!(s.undo_len(), steps + 1, "Add page stays one step");
        let pages = s.document.pages();
        let drawn: Vec<Extent> = pages
            .iter()
            .map(|p| Extent::of(p, Vec2::new(0.0, 0.0), s.page_reach(p)))
            .collect();
        for (i, a) in drawn.iter().enumerate() {
            for (j, b) in drawn.iter().enumerate().skip(i + 1) {
                let gap = gap(&pages[i]).min(gap(&pages[j]));
                assert!(
                    a.distance(*b) >= gap - 1e-6,
                    "pages {i} and {j}: {a:?} {b:?}"
                );
            }
        }
    }

    /// `0109` criterion 29: Add page never pushes a page. Pages the maker dragged next to and
    /// under the place the hoop's clearance would move the new page to stay where they are; the
    /// new page goes to the next free slot, the start of a new row below the lowest drawn extent.
    #[test]
    fn add_page_never_pushes_a_rearranged_page() {
        let mut s = Session::new(98_503);
        s.add_page_of_kind("drawing", None).unwrap();
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        let pages = s.document.pages();
        let (first, second, hoop) = (pages[0].clone(), pages[1].clone(), pages[2].clone());
        // Where Add page puts the next embroidery page by frames.
        let slot = hoop.origin.x + hoop.size.width.as_mm() + gap(&hoop);
        // The first page right of it: free by frames, not by the hoop bands (20 right, 36 left).
        let right = slot + hoop.size.width.as_mm() + gap(&first) + 5.0;
        assert!(s.move_page_to(&first.id, Point::new(right, hoop.origin.y)));
        // The second page under that place, where a move down past the first page would land.
        let below = hoop.origin.y + first.size.height.as_mm() + gap(&first) + 30.0;
        assert!(s.move_page_to(&second.id, Point::new(slot, below)));
        let before: Vec<(String, f64, f64)> = s
            .document
            .pages()
            .iter()
            .map(|p| (p.id.clone(), p.origin.x, p.origin.y))
            .collect();
        let steps = s.undo_len();
        s.add_page_of_kind("curvyo.embroidery", None).unwrap();
        assert_eq!(s.undo_len(), steps + 1, "Add page stays one step");
        let pages = s.document.pages();
        for (id, x, y) in &before {
            let p = pages.iter().find(|p| &p.id == id).unwrap();
            assert!(
                (p.origin.x - x).abs() < 1e-6 && (p.origin.y - y).abs() < 1e-6,
                "{id} moved"
            );
        }
        let drawn: Vec<Extent> = pages
            .iter()
            .map(|p| Extent::of(p, Vec2::new(0.0, 0.0), s.page_reach(p)))
            .collect();
        for (i, a) in drawn.iter().enumerate() {
            for (j, b) in drawn.iter().enumerate().skip(i + 1) {
                let gap = gap(&pages[i]).min(gap(&pages[j]));
                assert!(
                    a.distance(*b) >= gap - 1e-6,
                    "pages {i} and {j}: {a:?} {b:?}"
                );
            }
        }
        // The new row starts at the pages' left frame edge, its drawn top the second page's gap
        // under the lowest drawn extent (the second page's bottom).
        let new = pages.last().unwrap();
        let lowest = pages.iter().find(|p| p.id == second.id).unwrap();
        let top = lowest.origin.y + lowest.size.height.as_mm() + gap(lowest);
        assert!((new.origin.x - hoop.origin.x).abs() < 1e-6, "{new:?}");
        assert!(
            (new.origin.y - s.page_reach(new).top - top).abs() < 1e-6,
            "{new:?}"
        );
    }
}
