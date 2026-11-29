//! Handwriting to text: the pure steps from written strokes to the recogniser's line crops
//! (`specs/0158-pen-display` slice 6; ADR 0095 amendment W1 to W11).

mod baseline;
mod crop;
mod ink;
mod lines;
mod place;
mod render;

pub use baseline::{
    ANCHOR_SHARE, ANCHOR_SPREAD, BASELINE_WEIGHT, Baseline, CAP_SHARE, CLUSTER_GAP, H_PERCENTILE,
    MAX_SLOPE_DEGREES, SLOPE_ANCHORS, SLOPE_SPAN, TURN,
};
pub use crop::paddle_crop;
pub use ink::{Countdown, InkSet, InkStroke, Lift, RING_DELAY_MS};
pub use lines::{
    BAR_LENGTH, CHAIN_GAP, CHAIN_OVERLAP, DOT_DEPTH, LINE_SEPARATION, LOWER_TOP, MARK_DEPTH,
    MARK_HEIGHT, MARK_REACH, MARK_WIDEN, ORPHAN_REACH, RULE_HEIGHT, RULE_REACH, RULE_WIDTH,
    WrittenLine, group_lines,
};
pub use place::{
    FALLBACK_X_TO_CAP, MIN_HAND_CONFIDENCE, line_is_read, reaches_cap_height, text_origin,
    text_size,
};
pub use render::{
    ABOVE_BASELINE, BELOW_BASELINE, END_MARGIN, GreyLine, INK_PERCENTILE, MAX_COLUMNS, MIN_COLUMNS,
    PEN_WIDTH, render_line,
};
