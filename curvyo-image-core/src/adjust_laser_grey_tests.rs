use super::*;
use crate::adjust_plane::luminance;

/// The planes of a picture of `width` x `height` whose pixel `(x, y)` is `colour(x, y)`.
fn planes(width: u32, height: u32, colour: impl Fn(u32, u32) -> [u8; 3]) -> [GreyPlane; 3] {
    let mut grey = [Vec::new(), Vec::new(), Vec::new()];
    for y in 0..height {
        for x in 0..width {
            for (c, plane) in grey.iter_mut().zip(colour(x, y)) {
                c.push(plane);
            }
        }
    }
    grey.map(|grey| GreyPlane {
        width,
        height,
        grey,
    })
}

fn luminance_of(channels: &[GreyPlane; 3]) -> GreyPlane {
    let [r, g, b] = channels;
    GreyPlane {
        width: r.width,
        height: r.height,
        grey: (0..r.grey.len())
            .map(|i| luminance(r.grey[i], g.grey[i], b.grey[i]))
            .collect(),
    }
}

fn run(channels: &[GreyPlane; 3], r: u32, pct: u8, work: u64) -> GreyPlane {
    let mut run = LaserGreyRun::new(channels, luminance_of(channels), r, pct);
    let mut calls = 0;
    loop {
        calls += 1;
        let mut budget = work;
        if run.work(channels, &mut budget) {
            break;
        }
        assert!(calls < 100_000);
    }
    run.finish()
}

/// A vertical edge at x = 12 of a 24 x 9 picture, `left` and `right`; the middle row from x = 7
/// to 16 (the prototype's `row[7:17]`, `adrs.md` L1).
fn edge_row(left: [u8; 3], right: [u8; 3], pct: u8) -> Vec<u8> {
    let channels = planes(24, 9, |x, _| if x < 12 { left } else { right });
    let out = run(&channels, 4, pct, u64::MAX);
    out.grey[4 * 24 + 7..4 * 24 + 17].to_vec()
}

const PAIRS: [([u8; 3], [u8; 3]); 8] = [
    ([255, 0, 0], [0, 76, 0]),
    ([220, 60, 60], [60, 107, 60]),
    ([0, 0, 255], [19, 19, 0]),
    ([200, 0, 200], [0, 72, 72]),
    ([255, 0, 0], [0, 80, 0]),
    ([255, 0, 0], [0, 128, 0]),
    ([255, 0, 0], [0, 132, 0]),
    ([255, 0, 0], [255, 255, 255]),
];

/// Step 0 (a): the integer prototype `lg2.py` of `adrs.md` L1, row by row, at 60, 30 and 100 %.
#[test]
fn the_rows_of_the_prototype() {
    let expected: [(u8, [[u8; 10]; 8]); 3] = [
        (
            60,
            [
                [54, 78, 103, 127, 151, 0, 0, 5, 30, 54],
                [94, 109, 124, 140, 155, 33, 48, 64, 79, 94],
                [18, 0, 0, 0, 0, 91, 73, 55, 36, 18],
                [57, 77, 96, 116, 136, 0, 0, 18, 37, 57],
                [54, 79, 104, 129, 153, 0, 0, 7, 32, 57],
                [54, 31, 8, 0, 0, 184, 161, 138, 115, 92],
                [54, 31, 8, 0, 0, 186, 163, 140, 117, 94],
                [54, 54, 54, 54, 54, 255, 255, 255, 255, 255],
            ],
        ),
        (
            30,
            [
                [54, 66, 78, 90, 103, 5, 18, 30, 42, 54],
                [94, 102, 109, 117, 124, 64, 71, 79, 86, 94],
                [18, 9, 0, 0, 0, 55, 45, 36, 27, 18],
                [57, 67, 77, 87, 96, 18, 27, 37, 47, 57],
                [54, 67, 79, 92, 104, 7, 19, 32, 44, 57],
                [54, 45, 35, 26, 17, 129, 120, 111, 101, 92],
                [54, 45, 36, 26, 17, 131, 122, 112, 103, 94],
                [54, 54, 54, 54, 54, 255, 255, 255, 255, 255],
            ],
        ),
        (
            100,
            [
                [54, 95, 135, 176, 216, 0, 0, 0, 13, 54],
                [94, 119, 145, 170, 195, 0, 18, 43, 69, 94],
                [18, 0, 0, 0, 0, 140, 109, 79, 48, 18],
                [57, 90, 123, 156, 189, 0, 0, 0, 24, 57],
                [54, 95, 136, 178, 219, 0, 0, 0, 16, 57],
                [54, 13, 0, 0, 0, 255, 215, 174, 133, 92],
                [54, 13, 0, 0, 0, 255, 217, 176, 135, 94],
                [54, 43, 31, 20, 9, 255, 255, 255, 255, 255],
            ],
        ),
    ];
    for (pct, rows) in expected {
        for ((left, right), row) in PAIRS.into_iter().zip(rows) {
            assert_eq!(
                edge_row(left, right, pct),
                row,
                "{left:?} {right:?} {pct} %"
            );
        }
    }
}

/// `adrs.md` L1 table: the band means (1 to 4 px each side) at 60 % are at least 40 levels
/// apart for the two pairs of criterion 5, 30 for the two other pairs of criterion 6.
#[test]
fn the_edge_bands_differ_enough() {
    for ((left, right), need) in PAIRS[..4].iter().zip([40, 40, 30, 30]) {
        let row = edge_row(*left, *right, 60);
        let l: u32 = row[1..5].iter().map(|&g| u32::from(g)).sum();
        let r: u32 = row[5..9].iter().map(|&g| u32::from(g)).sum();
        assert!(l.abs_diff(r) >= 4 * need, "{left:?} {right:?} {l} {r}");
    }
}

/// Criterion 4: at 0 %, with r = 0 and on a neutral picture the output is the base grey byte
/// for byte.
#[test]
fn identity_cases_give_the_base_grey() {
    let colour = planes(24, 9, |x, y| {
        [
            u8::try_from(x * 10).unwrap(),
            u8::try_from(y * 20).unwrap(),
            77,
        ]
    });
    assert_eq!(run(&colour, 4, 0, u64::MAX), luminance_of(&colour));
    assert_eq!(run(&colour, 0, 100, u64::MAX), luminance_of(&colour));
    let grey = planes(24, 9, |x, y| [u8::try_from(x * 10 + y).unwrap(); 3]);
    assert_eq!(run(&grey, 4, 100, u64::MAX), luminance_of(&grey));
    assert_eq!(luminance_of(&grey).grey, grey[0].grey);
}

/// Criterion 6: more than r (Chebyshev) from every edge the output is the base grey, on
/// patches that touch along both axes.
#[test]
fn flat_areas_stay_flat() {
    let channels = planes(40, 40, |x, y| match (x < 20, y < 20) {
        (true, true) => [255, 0, 0],
        (false, true) => [0, 76, 0],
        (true, false) => [0, 0, 255],
        (false, false) => [19, 19, 0],
    });
    let out = run(&channels, 4, 100, u64::MAX);
    let base = luminance_of(&channels);
    for y in 0..40_usize {
        for x in 0..40_usize {
            let far =
                x.abs_diff(19).min(x.abs_diff(20)) > 4 && y.abs_diff(19).min(y.abs_diff(20)) > 4;
            if far {
                assert_eq!(out.grey[y * 40 + x], base.grey[y * 40 + x], "({x}, {y})");
            }
        }
    }
}

/// Criterion 15: a run in bands of one row gives the bytes of one run.
#[test]
fn a_run_in_bands_is_the_one_shot_run() {
    let channels = planes(31, 17, |x, y| {
        [
            u8::try_from((x * 37 + y * 11) % 256).unwrap(),
            u8::try_from((x * 7 + y * 53) % 256).unwrap(),
            u8::try_from((x * y) % 256).unwrap(),
        ]
    });
    assert_eq!(run(&channels, 3, 70, 1), run(&channels, 3, 70, u64::MAX));
}

/// A window wider than the picture reads the clamped edges as the prototype does.
#[test]
fn a_window_wider_than_the_picture_clamps() {
    let channels = planes(5, 3, |x, _| if x < 2 { [255, 0, 0] } else { [0, 76, 0] });
    let out = run(&channels, 6, 60, u64::MAX);
    assert_eq!(out.grey.len(), 15);
    assert!(out.grey[1] > out.grey[2], "{:?}", out.grey);
}
