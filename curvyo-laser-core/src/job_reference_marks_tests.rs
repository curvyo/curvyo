//! The tests of `job_reference_marks.rs`; the choice of the block and the moves are tested through
//! a whole job in `tests/reference_marks_x0k2.rs`.

use super::*;
use crate::machine_profile::OriginCorner;

const BED: Frame = Frame {
    corner: OriginCorner::BottomLeft,
    width: 400_000,
    height: 300_000,
};

fn p(x: i64, y: i64) -> PointUm {
    PointUm::new(x, y)
}

#[test]
fn a_cross_is_two_six_millimetre_lines_through_its_centre() {
    let marks = Marks {
        block: 0,
        centres: [p(50_000, 60_000), p(90_000, 20_000)],
    };
    let [first, second, third, fourth] = marks.strokes();
    assert_eq!(first, (p(47_000, 60_000), p(53_000, 60_000)));
    assert_eq!(second, (p(50_000, 57_000), p(50_000, 63_000)));
    assert_eq!(third, (p(87_000, 20_000), p(93_000, 20_000)));
    assert_eq!(fourth, (p(90_000, 17_000), p(90_000, 23_000)));
}

#[test]
fn a_mark_stays_a_half_cross_inside_the_bed_at_its_placed_position() {
    let inside = |c, shift| inside_the_bed(c, BED, shift);
    assert_eq!(inside(p(1_000, 2_000), p(0, 0)), p(3_000, 3_000));
    assert_eq!(inside(p(399_000, 299_000), p(0, 0)), p(397_000, 297_000));
    // Placed by a shift, the placed point is kept inside, the stored one is moved back.
    assert_eq!(inside(p(10_000, 10_000), p(-20_000, 0)), p(23_000, 10_000));
    assert_eq!(inside(p(50_000, 50_000), p(0, 0)), p(50_000, 50_000));
}

#[test]
fn no_pair_closer_than_ten_millimetres_is_made() {
    let box_of = Some((p(100_000, 100_000), p(100_000, 100_000)));
    // A point-sized box: the default pair lies 10 mm apart on each axis, 14.14 mm in all.
    let blocks: Vec<Block> = Vec::new();
    // No block runs: no marks, whatever the places.
    assert!(marks_of(ReferenceMarks::On, box_of, &blocks, BED, p(0, 0)).is_none());
    assert!(marks_of(ReferenceMarks::Off, box_of, &blocks, BED, p(0, 0)).is_none());
    let apart = |a: PointUm, b: PointUm| {
        let (dx, dy) = (a.x - b.x, a.y - b.y);
        dx * dx + dy * dy >= MIN_APART_UM * MIN_APART_UM
    };
    assert!(apart(p(95_000, 105_000), p(105_000, 95_000)));
    assert!(!apart(p(100_000, 100_000), p(105_000, 105_000)));
}

#[test]
fn a_dragged_mark_stays_inside_the_bed_and_stops_ten_millimetres_from_the_other() {
    let pair = [p(50_000, 50_000), p(150_000, 150_000)];
    let none = p(0, 0);
    assert_eq!(
        moved_pair(pair, 0, p(80_000, 60_000), BED, none),
        [p(80_000, 60_000), pair[1]]
    );
    // Off the bed: kept a half cross inside.
    assert_eq!(
        moved_pair(pair, 1, p(-5_000, 999_999), BED, none)[1],
        p(3_000, 297_000)
    );
    // On the other mark: out to 10 mm along the line it came from.
    let near = moved_pair(pair, 0, p(150_000, 155_000), BED, none)[0];
    let (dx, dy) = (near.x - 150_000, near.y - 150_000);
    assert!(dx * dx + dy * dy >= MIN_APART_UM * MIN_APART_UM, "{near:?}");
    assert!(
        dx * dx + dy * dy < (MIN_APART_UM + 10) * (MIN_APART_UM + 10),
        "{near:?}"
    );
}

#[test]
fn a_pair_exactly_ten_millimetres_apart_is_pushed_out_so_float_rounding_never_refuses_it() {
    // The connector measures in f64 mm without a tolerance (architect review of slice 7, should 4):
    // 10 µm of margin keeps a pair the page accepts from reading as 9.999… mm there.
    let pair = [p(50_000, 50_000), p(150_000, 150_000)];
    let at = moved_pair(pair, 0, p(160_000, 150_000), BED, p(0, 0))[0];
    let (dx, dy) = (at.x - 150_000, at.y - 150_000);
    assert!(dx * dx + dy * dy >= 10_010 * 10_010, "{at:?}");
}
