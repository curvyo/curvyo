//! The text box of a tape number on the screen, and whether it fits the frame and the bands
//! (`specs/fr9h-bed-ruler-label-clipping` criteria 1 to 4).

use curvyo_laser_core::{GridLayout, TAPE_BAND_MM, TapeEdge};

/// The height of a tape number's box in CSS px: the 11 px label font at line height 1.
pub const TAPE_LABEL_HEIGHT_PX: f64 = 11.0;
/// The advance of one digit (and of the minus sign) of the 11 px tabular label font, in CSS px,
/// rounded up so a text is never taken as narrower than it is.
pub const TAPE_LABEL_ADVANCE_PX: f64 = 7.0;
/// The gap between a tick and a number along a tape, in CSS px.
const ALONG_GAP_PX: f64 = 2.0;
/// The gap between the band's inner edge and a number of a top or bottom tape, in CSS px.
const ACROSS_GAP_PX: f64 = 1.0;
/// A box may overhang an edge by this much and still count as inside (sub-pixel rounding).
const FIT_TOLERANCE_PX: f64 = 0.01;

/// An axis-aligned rectangle in screen CSS px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenBox {
    /// Left edge.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Right edge.
    pub right: f64,
    /// Bottom edge.
    pub bottom: f64,
}

impl ScreenBox {
    /// The box spanned by two opposite corners, in either order.
    #[must_use]
    pub fn spanning(a: (f64, f64), b: (f64, f64)) -> Self {
        Self {
            left: a.0.min(b.0),
            top: a.1.min(b.1),
            right: a.0.max(b.0),
            bottom: a.1.max(b.1),
        }
    }

    /// Whether `self` lies inside `frame`.
    #[must_use]
    pub fn inside(&self, frame: &Self) -> bool {
        self.left >= frame.left - FIT_TOLERANCE_PX
            && self.top >= frame.top - FIT_TOLERANCE_PX
            && self.right <= frame.right + FIT_TOLERANCE_PX
            && self.bottom <= frame.bottom + FIT_TOLERANCE_PX
    }

    /// Whether `self` and `other` share area (touching edges do not count).
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.left < other.right - FIT_TOLERANCE_PX
            && other.left < self.right - FIT_TOLERANCE_PX
            && self.top < other.bottom - FIT_TOLERANCE_PX
            && other.top < self.bottom - FIT_TOLERANCE_PX
    }
}

/// The box of the text `text` of a number anchored at `anchor` (the tick end at the band's inner
/// side) on `edge`, where the host draws it: the top left corner of the box is what the session
/// sends as the label's position, the host adds nothing.
#[must_use]
pub fn text_box(edge: TapeEdge, anchor: (f64, f64), text: &str) -> ScreenBox {
    #[allow(clippy::cast_precision_loss)] // a few characters
    let width = text.chars().count() as f64 * TAPE_LABEL_ADVANCE_PX;
    let height = TAPE_LABEL_HEIGHT_PX;
    let (left, top) = match edge {
        TapeEdge::Bottom => (anchor.0 + ALONG_GAP_PX, anchor.1 - ACROSS_GAP_PX - height),
        TapeEdge::Top => (anchor.0 + ALONG_GAP_PX, anchor.1 + ACROSS_GAP_PX),
        TapeEdge::Left => (anchor.0 + ALONG_GAP_PX, anchor.1 - height / 2.0),
        TapeEdge::Right => (anchor.0 - ALONG_GAP_PX - width, anchor.1 - height / 2.0),
    };
    ScreenBox {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// How a page's document millimetres map to screen CSS px: `scale` px per mm, the page's top left
/// corner at `(left, top)`.
#[derive(Debug, Clone, Copy)]
pub struct Mapping {
    /// CSS px per mm.
    pub scale: f64,
    /// Screen x of the page's left edge.
    pub left: f64,
    /// Screen y of the page's top edge.
    pub top: f64,
}

impl Mapping {
    fn point(self, x: f64, y: f64) -> (f64, f64) {
        (self.left + x * self.scale, self.top + y * self.scale)
    }
}

/// A tape number that fits: its edge, its text and its box.
#[derive(Debug, Clone, PartialEq)]
pub struct FittingNumber {
    /// The edge of the tape.
    pub edge: TapeEdge,
    /// The text.
    pub text: String,
    /// Where the host draws it.
    pub boxed: ScreenBox,
}

const fn is_vertical(edge: TapeEdge) -> bool {
    matches!(edge, TapeEdge::Left | TapeEdge::Right)
}

/// The numbers of `grid` on its page at every `step` mm, whose box lies inside the grid's frame
/// (the bed inset by the padding, `specs/fr9h` criterion 10) and off the bands of the other tapes. The top and bottom numbers may
/// stand beside the left and right band, because their first or last number sits there by design
/// (`specs/fr9h` criterion 5); every other band is kept clear.
#[must_use]
pub fn fitting_numbers(grid: &GridLayout, at: Mapping, step: i64) -> Vec<FittingNumber> {
    let area = grid.area;
    let (left, top) = (area.left, area.top);
    let (right, bottom) = (area.left + area.width, area.top + area.height);
    let frame = ScreenBox::spanning(at.point(left, top), at.point(right, bottom));
    let band = |edge: TapeEdge| {
        let (x0, y0, x1, y1) = match edge {
            TapeEdge::Bottom => (left, bottom - TAPE_BAND_MM, right, bottom),
            TapeEdge::Top => (left, top, right, top + TAPE_BAND_MM),
            TapeEdge::Left => (left, top, left + TAPE_BAND_MM, bottom),
            TapeEdge::Right => (right - TAPE_BAND_MM, top, right, bottom),
        };
        ScreenBox::spanning(at.point(x0, y0), at.point(x1, y1))
    };
    let mut out = Vec::new();
    for tape in &grid.tapes {
        let keep_off: Vec<ScreenBox> = grid
            .tapes
            .iter()
            .filter(|o| o.edge != tape.edge && (is_vertical(tape.edge) || !is_vertical(o.edge)))
            .map(|o| band(o.edge))
            .collect();
        for number in tape.numbers.iter().filter(|n| n.mm.rem_euclid(step) == 0) {
            let text = number.mm.to_string();
            let boxed = text_box(tape.edge, at.point(number.at.x, number.at.y), &text);
            if boxed.inside(&frame) && !keep_off.iter().any(|b| boxed.overlaps(b)) {
                out.push(FittingNumber {
                    edge: tape.edge,
                    text,
                    boxed,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_stands_where_the_host_used_to_translate_it() {
        let anchor = (100.0, 50.0);
        let bottom = text_box(TapeEdge::Bottom, anchor, "50");
        assert_eq!((bottom.left, bottom.top), (102.0, 38.0));
        assert_eq!((bottom.right, bottom.bottom), (116.0, 49.0));
        let right = text_box(TapeEdge::Right, anchor, "50");
        assert_eq!((right.left, right.right), (84.0, 98.0));
        assert_eq!((right.top, right.bottom), (44.5, 55.5));
    }

    #[test]
    fn touching_boxes_do_not_overlap_and_a_box_on_the_edge_is_inside() {
        let a = ScreenBox::spanning((0.0, 0.0), (10.0, 10.0));
        let b = ScreenBox::spanning((10.0, 0.0), (20.0, 10.0));
        assert!(!a.overlaps(&b));
        assert!(a.inside(&a));
        assert!(!b.inside(&a));
    }

    use curvyo_document_core::{DocumentSize, Length, OriginCorner};
    use curvyo_laser_core::{GridSpec, TapeEdges, layout};

    /// CSS px per mm at 100 % zoom.
    const PX_PER_MM_100: f64 = 96.0 / 25.4;
    const CORNERS: [OriginCorner; 4] = [
        OriginCorner::BottomLeft,
        OriginCorner::BottomRight,
        OriginCorner::TopLeft,
        OriginCorner::TopRight,
    ];

    fn tapes(on: [bool; 4]) -> TapeEdges {
        TapeEdges {
            bottom: on[0],
            left: on[1],
            top: on[2],
            right: on[3],
        }
    }

    fn numbers(
        w: f64,
        h: f64,
        corner: OriginCorner,
        on: [bool; 4],
        zoom: f64,
    ) -> Vec<FittingNumber> {
        let spec = GridSpec {
            spacing: Length::from_mm(10.0),
            major_every: 5,
            tapes: tapes(on),
            corner,
            origin_x: Length::from_mm(0.0),
            origin_y: Length::from_mm(0.0),
            padding: curvyo_laser_core::GridPadding::none(),
        };
        let grid = layout(spec, DocumentSize::from_mm(w, h));
        let at = Mapping {
            scale: zoom * PX_PER_MM_100,
            left: 40.0,
            top: 30.0,
        };
        let scale_for_step = at.scale;
        let step = super::super::labels::number_step(scale_for_step);
        fitting_numbers(&grid, at, step)
    }

    fn texts(list: &[FittingNumber], edge: TapeEdge) -> Vec<i64> {
        let mut v: Vec<i64> = list
            .iter()
            .filter(|n| n.edge == edge)
            .map(|n| n.text.parse().unwrap())
            .collect();
        v.sort_unstable();
        v
    }

    fn range(from: i64, to: i64) -> Vec<i64> {
        (from..=to).step_by(50).collect()
    }

    /// Criterion 5 (with 1 and 4): the example bed, origin bottom left, all four tapes on.
    #[test]
    fn the_far_end_and_the_centred_ends_are_left_out_on_a_400_by_300_bed() {
        let n = numbers(400.0, 300.0, OriginCorner::BottomLeft, [true; 4], 1.0);
        assert_eq!(texts(&n, TapeEdge::Bottom), range(0, 350));
        assert_eq!(texts(&n, TapeEdge::Top), range(0, 350));
        assert_eq!(texts(&n, TapeEdge::Left), range(50, 250));
        assert_eq!(texts(&n, TapeEdge::Right), range(50, 250));
    }

    /// Criterion 5 and 4: the other three origin corners show the mirrored sets.
    #[test]
    fn the_other_three_origin_corners_show_the_mirrored_sets() {
        for corner in &CORNERS[1..] {
            let n = numbers(400.0, 300.0, *corner, [true; 4], 1.0);
            let right = matches!(corner, OriginCorner::BottomRight | OriginCorner::TopRight);
            let across = if right { range(50, 400) } else { range(0, 350) };
            assert_eq!(texts(&n, TapeEdge::Bottom), across, "{corner:?}");
            assert_eq!(texts(&n, TapeEdge::Top), across, "{corner:?}");
            assert_eq!(texts(&n, TapeEdge::Left), range(50, 250), "{corner:?}");
            assert_eq!(texts(&n, TapeEdge::Right), range(50, 250), "{corner:?}");
        }
    }

    /// Criterion 6: 12 numbers on a 600 mm bottom tape, the 600 left out.
    #[test]
    fn a_600_mm_bottom_tape_shows_twelve_numbers() {
        let n = numbers(600.0, 400.0, OriginCorner::BottomLeft, [true; 4], 1.0);
        assert_eq!(texts(&n, TapeEdge::Bottom), range(0, 550));
        assert_eq!(texts(&n, TapeEdge::Bottom).len(), 12);
    }

    /// Criterion 7: a tape that is off has no numbers.
    #[test]
    fn a_tape_that_is_off_has_no_numbers() {
        let n = numbers(
            400.0,
            300.0,
            OriginCorner::BottomLeft,
            [true, false, true, false],
            1.0,
        );
        assert!(texts(&n, TapeEdge::Left).is_empty() && texts(&n, TapeEdge::Right).is_empty());
        assert_eq!(texts(&n, TapeEdge::Bottom).first(), Some(&0));
    }

    /// Criteria 2 and 3: thinning comes first, then the fit; a number that fits is never left out
    /// because a neighbour was (the thinned list is the full list of its step minus the far end).
    #[test]
    fn thinning_comes_first_and_no_number_that_fits_is_left_out() {
        // At 10 % the step is 200 mm; the 1000 at the far end sticks out and is left out.
        let n = numbers(1000.0, 800.0, OriginCorner::BottomLeft, [true; 4], 0.1);
        let bottom = texts(&n, TapeEdge::Bottom);
        assert_eq!(bottom, (0..=800).step_by(200).collect::<Vec<i64>>());
    }

    /// Criteria 1, 4 and 8: for every origin corner, tape combination, zoom and bed size no
    /// number's box sticks out of the frame or lies on a band it must keep off.
    #[test]
    fn no_tape_number_sticks_out_of_the_frame_or_onto_a_band() {
        for (w, h) in [(400.0, 300.0), (600.0, 400.0), (20.0, 20.0)] {
            for corner in CORNERS {
                for mask in 0..16_u8 {
                    let on = [0, 1, 2, 3].map(|i| mask & (1 << i) != 0);
                    for zoom in [0.05, 0.25, 1.0, 8.0] {
                        for n in numbers(w, h, corner, on, zoom) {
                            let frame = ScreenBox::spanning(
                                (40.0, 30.0),
                                (
                                    40.0 + w * zoom * PX_PER_MM_100,
                                    30.0 + h * zoom * PX_PER_MM_100,
                                ),
                            );
                            assert!(n.boxed.inside(&frame), "{n:?} {w}x{h} {corner:?} {zoom}");
                            let band = |x0: f64, y0: f64, x1: f64, y1: f64| {
                                let k = zoom * PX_PER_MM_100;
                                ScreenBox::spanning(
                                    (40.0 + x0 * k, 30.0 + y0 * k),
                                    (40.0 + x1 * k, 30.0 + y1 * k),
                                )
                            };
                            let bands = [
                                (TapeEdge::Bottom, band(0.0, h - 5.0, w, h)),
                                (TapeEdge::Left, band(0.0, 0.0, 5.0, h)),
                                (TapeEdge::Top, band(0.0, 0.0, w, 5.0)),
                                (TapeEdge::Right, band(w - 5.0, 0.0, w, h)),
                            ];
                            let side = |e: TapeEdge| matches!(e, TapeEdge::Left | TapeEdge::Right);
                            for (i, (edge, b)) in bands.iter().enumerate() {
                                if on[i] && *edge != n.edge && (side(n.edge) || !side(*edge)) {
                                    assert!(!n.boxed.overlaps(b), "{n:?} on {edge:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// `specs/fr9h` criterion 10: with a padding the slice 1 rule is evaluated against the inset
    /// frame, so a padded bed numbers exactly as an unpadded bed of the inset's size, and no box
    /// leaves the inset in screen px.
    #[test]
    fn the_fit_rule_applies_to_the_inset_tapes() {
        use curvyo_laser_core::GridPadding;
        let pad = |top, right, bottom, left| GridPadding {
            top: Length::from_mm(top),
            right: Length::from_mm(right),
            bottom: Length::from_mm(bottom),
            left: Length::from_mm(left),
        };
        for corner in CORNERS {
            let spec = GridSpec {
                spacing: Length::from_mm(10.0),
                major_every: 5,
                tapes: tapes([true; 4]),
                corner,
                origin_x: Length::from_mm(0.0),
                origin_y: Length::from_mm(0.0),
                padding: pad(10.0, 20.0, 30.0, 20.0),
            };
            let grid = layout(spec, DocumentSize::from_mm(400.0, 300.0));
            let at = Mapping {
                scale: PX_PER_MM_100,
                left: 40.0,
                top: 30.0,
            };
            let padded = fitting_numbers(&grid, at, 50);
            let plain = numbers(360.0, 260.0, corner, [true; 4], 1.0);
            for edge in [
                TapeEdge::Bottom,
                TapeEdge::Top,
                TapeEdge::Left,
                TapeEdge::Right,
            ] {
                assert_eq!(
                    texts(&padded, edge),
                    texts(&plain, edge),
                    "{corner:?} {edge:?}"
                );
            }
            let frame = ScreenBox::spanning(
                (at.left + 20.0 * at.scale, at.top + 10.0 * at.scale),
                (at.left + 380.0 * at.scale, at.top + 270.0 * at.scale),
            );
            assert!(padded.iter().all(|n| n.boxed.inside(&frame)), "{corner:?}");
        }
    }
}
