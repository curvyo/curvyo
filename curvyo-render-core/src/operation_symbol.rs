//! The symbol pills of the output page (`docs/ui-elements.md` §13, `specs/0101-laser-operations`
//! ux-notes 13.3, `specs/0164-ui-consistency` slice S3): one rounded pill per object, View:
//! Operations only, holding one 16 px symbol per kind the object is in.
//!
//! The pill sits centred 6 px above the object (Frage 459 A); while the object shows its transform
//! handles it takes the corner anchor right of the top-right corner, mirrored to the top-left at
//! the viewport edge. A pill never lies over a transform handle: it moves past the handles it
//! would touch, `HANDLE_GAP_PX` clear of their glyphs, and is not drawn when no place is left. A
//! pill is drawn only when its item is on screen and it does not collide with a pill already drawn;
//! at most `CHIP_CAP` pills are drawn per frame (the summary counts the rest). One cell can show the
//! × of its removal instead of its symbol, plain under the pointer or armed (`specs/0165`
//! criterion 6).

use curvyo_document_core::{Angle, Point, ViewTransform};

use crate::glyphs::{DrawList, rounded_rect};
pub(crate) use crate::kind_symbol::{polyline, rect_outline};
use crate::kind_symbol::{remove_mark, symbol};
use crate::select_decoration::TransformHandleGlyph;
use crate::theme::{OP_CHIP_GROUND, OP_LANE_LINE};

/// The pill's height, screen pixels.
pub const CHIP_PX: f64 = 22.0;
/// The padding above and below the pill's symbol cells, screen pixels.
pub const PILL_PADDING_PX: f64 = 3.0;
/// The padding left and right of the pill's symbol cells, screen pixels: 7 px more than above and
/// below (`specs/0165` criterion 5, 4 px more by `specs/0166` "Also in this PR").
pub const PILL_SIDE_PADDING_PX: f64 = 10.0;
/// The side of one symbol cell, screen pixels.
pub const CELL_PX: f64 = 16.0;
/// The gap between two symbol cells of one pill, screen pixels.
pub const CHIP_GAP_PX: f64 = 4.0;
/// The corner anchor starts this far right of the object's top-right corner, screen pixels.
pub const CHIP_OFFSET_X_PX: f64 = 10.0;
/// The pill's bottom edge sits this far above the object's top edge, screen pixels.
pub const CHIP_OFFSET_Y_PX: f64 = 6.0;
/// The most pills of one frame.
pub const CHIP_CAP: usize = 500;
/// The least distance between a pill and a transform handle glyph, screen pixels.
pub const HANDLE_GAP_PX: f64 = 4.0;
/// How many handles in a row a pill moves past before it gives up its place.
const HANDLE_STEPS: usize = 16;
/// The width of the symbol outlines (Cut, Cut-out, Engrave + Outline), screen pixels; the outline
/// is drawn inside its cell, half its width in from the cell edge.
pub(crate) const OUTLINE_PX: f64 = 1.5;

/// The width of a pill of `count` symbols, screen pixels: `12 + 16n + 4(n - 1)`.
#[must_use]
pub fn pill_width(count: usize) -> f64 {
    // At most five symbols per object: the count is small.
    #[allow(clippy::cast_precision_loss)]
    let n = count.max(1) as f64;
    2.0 * PILL_SIDE_PADDING_PX + CELL_PX * n + CHIP_GAP_PX * (n - 1.0)
}

/// The symbol of one kind (ux-notes section 3). Cut and Cut-out are red; the rest ink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    /// A solid square outline, 1.5 px.
    Cut,
    /// A dashed square outline, 1.5 px, dash 4 on 2.
    CutOut,
    /// A dotted line through the middle, round dots every 3 px.
    Score,
    /// A square with three 45 degree hatch lines inside, 1 px.
    Engrave,
    /// The Engrave hatch with a 1.5 px square outline.
    EngraveOutline,
    /// Image (`specs/0123` UX notes 2.1): a dot ramp of 2 x 2 squares on a 4 px pitch, four
    /// columns of 4, 3, 2 and 1 dots.
    Image,
    /// A plotter's Draw (`0159` 7.1): a pen nib slanting up to the right.
    Draw,
    /// A plotter's Perforate (`0159` 19.1): the Cut square (2.25 to 13.75) dashed 1.5 on 1.5.
    Perforate,
    /// Embroidery Running stitch (`0160` 2): one dashed line through the middle.
    RunningStitch,
    /// Embroidery Tatami fill: three staggered dashed rows.
    TatamiFill,
    /// Embroidery Satin: a zigzag column.
    Satin,
    /// Embroidery Bean (`0160` 18.1): the Running line at 2.5 px, dashes 3 on 1.5.
    BeanStitch,
    /// Embroidery Manual: a 1 px polyline with a filled 3 x 3 square on each of its four nodes.
    ManualStitch,
    /// Embroidery Zigzag: an open zigzag along the line.
    ZigzagStitch,
    /// Embroidery E-stitch (`0160` 19.1): a base line with three arms up, a blanket stitch.
    EStitch,
    /// Embroidery Ripple: three concentric 32-gons, radii 6.5, 4 and 1.5.
    Ripple,
    /// Embroidery Satin column (`0160` 20.1): two rails widening to the right with a zigzag
    /// between them.
    SatinColumn,
    /// Embroidery Contour (`0160` 21.1): three nested closed squares, sides 12, 7 and 2.
    Contour,
    /// Embroidery Guided (`0160` 21.1): three dashed arcs, rows that follow a curve.
    Guided,
    /// Embroidery Meander: one square wave, one continuous line.
    Meander,
    /// Embroidery Circular: a spiral of two turns.
    Circular,
    /// Embroidery Gradient: four dashed rows thinning out.
    Gradient,
    /// Embroidery Pattern stitch (`0160` 26.1): a line with three open diamonds standing on it.
    PatternStitch,
    /// Embroidery Cross stitch: four X's in a 2 x 2 grid.
    CrossStitch,
    /// Embroidery Tartan: a square with two stripes each way, a plaid.
    Tartan,
    /// Embroidery Lettering (`0160` criterion 187): a letter A with a needle beside it.
    Lettering,
    /// CNC Profile outside (`0161` 2): a solid inner square in a dashed outer one.
    ProfileOutside,
    /// CNC Profile inside: a solid outer square around a dashed inner one.
    ProfileInside,
    /// CNC Profile on the line (`0161` 18.1): a 1 px square with the same square dashed on it.
    ProfileOnLine,
    /// CNC Pocket: a 1 px outer square, a dashed square inside it and a small solid one.
    Pocket,
    /// CNC Drill: a 1 px circle with a filled 3 x 3 square at its centre.
    Drill,
    /// CNC V-carve (`0161` 19.1): a V-groove, the polyline (2, 3) (8, 13) (14, 3).
    VCarve,
    /// CNC Face (`bn46`): a 1 px square with the raster zigzag dashed inside.
    Face,
    /// CNC Bore: a 1 px circle with a dashed ring inside and a small solid square.
    Bore,
    /// CNC Chamfer: a section of an edge with the broken corner heavy.
    Chamfer,
    /// CNC Dogbone slot: a 1 px rectangle with a circle on each corner.
    Dogbone,
    /// A plotter's Wavy (`0159` 20.1): a closed box with two waves on its top and bottom edges.
    Wavy,
    /// A plotter's Deboss: a line pressed in, a V in its middle.
    Deboss,
    /// A plotter's Engrave (`engrave_line`, not the laser's Engrave): a line with three slanted
    /// 1 px scratches.
    EngraveLine,
    /// A plotter's Foil: a closed ribbon.
    Foil,
}

/// The dots of the Image glyph by column: the rows (0 to 3) that hold a dot.
pub(crate) const IMAGE_RAMP: [&[u8]; 4] = [&[0, 1, 2, 3], &[0, 1, 3], &[0, 2], &[1]];

/// One object to mark: its box in document millimetres and the symbols of its kinds, in kind order.
#[derive(Debug, Clone, PartialEq)]
pub struct ChipItem {
    /// The object's box, `(min, max)`.
    pub bounds: (Point, Point),
    /// One symbol per kind the object is in; a repeated kind is given once.
    pub glyphs: Vec<Glyph>,
    /// The symbols of `glyphs` drawn in `--panel-muted-fg`: kinds that hold the object but do
    /// not run it (Output off, `0101` UX notes 13.2; a vector shape in Image, `specs/0123`
    /// criterion 48).
    pub muted: Vec<Glyph>,
    /// The object shows its own transform handles (it is the one selected object): the pill takes
    /// the corner anchor instead of the centred one.
    pub handles: bool,
}

/// What a cell of a pill shows instead of its symbol (`specs/0165` criterion 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellMark {
    /// The pointer is over the cell: an × in ink.
    Remove,
    /// The cell is armed: a `--destructive` ground with a white ×.
    Armed,
}

/// The one marked cell of a frame: the symbol `glyph` of the pill of `items[item]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkedCell {
    /// The index of the item in the items drawn.
    pub item: usize,
    /// The symbol whose cell is marked.
    pub glyph: Glyph,
    /// What the cell shows.
    pub mark: CellMark,
}

/// One drawn symbol cell: the item's index, its symbol and its screen rectangle
/// `(x0, y0, x1, y1)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PillCell {
    /// The index of the item in the items drawn.
    pub item: usize,
    /// The symbol of the cell.
    pub glyph: Glyph,
    /// The cell's screen rectangle.
    pub rect: (f64, f64, f64, f64),
}

/// The pills of `items`, in order, for a canvas of `canvas` screen pixels, with no transform handle
/// on screen. Items that are off the canvas get none; a pill that would collide with one already
/// placed is skipped.
#[must_use]
pub fn chips_list(items: &[ChipItem], canvas: (f64, f64), view: ViewTransform) -> DrawList {
    chips_list_clear_of(items, canvas, view, &[])
}

/// [`chips_list`] with the transform handles `handles` on screen: no pill lies over one.
#[must_use]
pub fn chips_list_clear_of(
    items: &[ChipItem],
    canvas: (f64, f64),
    view: ViewTransform,
    handles: &[TransformHandleGlyph],
) -> DrawList {
    chips_list_marked(items, canvas, view, handles, None)
}

/// [`chips_list_clear_of`] with the cell `marked` showing its × instead of its symbol.
#[must_use]
pub fn chips_list_marked(
    items: &[ChipItem],
    canvas: (f64, f64),
    view: ViewTransform,
    handles: &[TransformHandleGlyph],
    marked: Option<MarkedCell>,
) -> DrawList {
    let mut list = DrawList::default();
    let origin = view.document_to_screen(Point::new(0.0, 0.0));
    let scale = view.scale();
    let to_doc = |x: f64, y: f64| Point::new((x - origin.0) / scale, (y - origin.1) / scale);
    for (index, rect) in placed_pills(items, canvas, view, handles) {
        let mark = marked
            .filter(|m| m.item == index)
            .map(|m| (m.glyph, m.mark));
        list.extend(pill(&items[index], rect, &to_doc, scale, mark));
    }
    list
}

/// Every symbol cell of the pills [`chips_list_clear_of`] draws, in drawing order.
#[must_use]
pub fn pill_cells(
    items: &[ChipItem],
    canvas: (f64, f64),
    view: ViewTransform,
    handles: &[TransformHandleGlyph],
) -> Vec<PillCell> {
    placed_pills(items, canvas, view, handles)
        .into_iter()
        .flat_map(|(index, rect)| {
            (0_u32..)
                .zip(&items[index].glyphs)
                .map(move |(at, &glyph)| {
                    let (x, y) = cell_origin(rect, at);
                    PillCell {
                        item: index,
                        glyph,
                        rect: (x, y, x + CELL_PX, y + CELL_PX),
                    }
                })
        })
        .collect()
}

/// The screen rectangle of each pill drawn, with its item's index: items off the canvas, pills
/// that collide with one placed before or have no place left, and pills past the cap are left
/// out.
fn placed_pills(
    items: &[ChipItem],
    canvas: (f64, f64),
    view: ViewTransform,
    handles: &[TransformHandleGlyph],
) -> Vec<(usize, (f64, f64, f64, f64))> {
    let blocked: Vec<(f64, f64, f64, f64)> = handles
        .iter()
        .map(|handle| {
            let (x, y) = view.document_to_screen(handle.position);
            let (w, h) = handle.kind.footprint_px();
            let (hw, hh) = (w / 2.0 + HANDLE_GAP_PX, h / 2.0 + HANDLE_GAP_PX);
            (x - hw, y - hh, x + hw, y + hh)
        })
        .collect();
    let mut placed: Vec<(usize, (f64, f64, f64, f64))> = Vec::new();
    if view.scale() <= 0.0 {
        return placed;
    }
    for (index, item) in items.iter().enumerate() {
        if item.glyphs.is_empty() {
            continue;
        }
        let (min, max) = item.bounds;
        let (sx0, sy0) = view.document_to_screen(min);
        let (sx1, sy1) = view.document_to_screen(max);
        // Off the canvas: the whole item is outside the viewport.
        if sx1 < 0.0 || sy1 < 0.0 || sx0 > canvas.0 || sy0 > canvas.1 {
            continue;
        }
        if placed.len() >= CHIP_CAP {
            break;
        }
        let Some(rect) = pill_rect(item, (sx0, sy0, sx1), canvas.0, &blocked) else {
            continue;
        };
        if placed.iter().any(|(_, other)| overlaps(*other, rect)) {
            continue;
        }
        placed.push((index, rect));
    }
    placed
}

/// The top-left corner of the cell `index` of the pill over the screen rectangle `rect`.
fn cell_origin(rect: (f64, f64, f64, f64), index: u32) -> (f64, f64) {
    (
        rect.0 + PILL_SIDE_PADDING_PX + f64::from(index) * (CELL_PX + CHIP_GAP_PX),
        rect.1 + PILL_PADDING_PX,
    )
}

/// The screen rectangle of the pill of `item` whose box spans `x0..x1` with its top edge at `top`
/// (`(x0, top, x1)`), on a canvas `width` wide, clear of the handle boxes `blocked`; `None` when
/// no place is left.
fn pill_rect(
    item: &ChipItem,
    (x0, top, x1): (f64, f64, f64),
    width: f64,
    blocked: &[(f64, f64, f64, f64)],
) -> Option<(f64, f64, f64, f64)> {
    let w = pill_width(item.glyphs.len());
    let y = top - CHIP_OFFSET_Y_PX - CHIP_PX;
    let at = |left: f64| (left, y, left + w, y + CHIP_PX);
    let fits = |left: f64| left >= 0.0 && left + w <= width;
    if item.handles {
        // Right of the corner past the handles there; else left of the top-left corner.
        let right = clear(at(x1 + CHIP_OFFSET_X_PX), blocked, 1.0);
        if fits(right.0) {
            return Some(right);
        }
        let left = clear(at(x0 - CHIP_OFFSET_X_PX - w), blocked, -1.0);
        return fits(left.0).then_some(left);
    }
    // Centred over the object, moved inside the canvas when it would leave it (Proposal); past a
    // handle it would touch, to the right, else to the left.
    let centred = at((f64::midpoint(x0, x1) - w / 2.0).min(width - w).max(0.0));
    [1.0, -1.0]
        .into_iter()
        .map(|direction| clear(centred, blocked, direction))
        .find(|rect| fits(rect.0))
}

/// `rect` moved along x in `direction` (1 right, -1 left) past every box of `blocked` it touches.
/// After `HANDLE_STEPS` moves it is returned off the canvas, so the caller drops it.
fn clear(
    mut rect: (f64, f64, f64, f64),
    blocked: &[(f64, f64, f64, f64)],
    direction: f64,
) -> (f64, f64, f64, f64) {
    for _ in 0..HANDLE_STEPS {
        let Some(hit) = blocked.iter().find(|b| overlaps(**b, rect)) else {
            return rect;
        };
        let w = rect.2 - rect.0;
        let left = if direction > 0.0 { hit.2 } else { hit.0 - w };
        rect = (left, rect.1, left + w, rect.3);
    }
    (f64::NEG_INFINITY, rect.1, f64::NEG_INFINITY, rect.3)
}

fn overlaps(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// One pill over the screen rectangle `rect`: a 1 px `--lane-line` edge, the `--toolbar-bg`
/// ground, both fully rounded, and the symbols in their cells, in muted ink when muted; the cell of
/// the symbol in `mark` shows its × instead.
fn pill(
    item: &ChipItem,
    rect: (f64, f64, f64, f64),
    to_doc: &dyn Fn(f64, f64) -> Point,
    scale: f64,
    mark: Option<(Glyph, CellMark)>,
) -> DrawList {
    let (w, h) = (rect.2 - rect.0, rect.3 - rect.1);
    let centre = to_doc(rect.0 + w / 2.0, rect.1 + h / 2.0);
    let flat = Angle::from_radians(0.0);
    let mut list = rounded_rect(
        centre,
        (w / scale, h / scale),
        h / 2.0 / scale,
        flat,
        OP_LANE_LINE,
    );
    list.extend(rounded_rect(
        centre,
        ((w - 2.0) / scale, (h - 2.0) / scale),
        (h - 2.0) / 2.0 / scale,
        flat,
        OP_CHIP_GROUND,
    ));
    for (index, glyph) in (0_u32..).zip(&item.glyphs) {
        let (cell_x, cell_y) = cell_origin(rect, index);
        let at = |x: f64, y: f64| to_doc(cell_x + x, cell_y + y);
        match mark.filter(|(marked, _)| marked == glyph) {
            Some((_, cell_mark)) => list.extend(remove_mark(cell_mark, &at, scale)),
            None => list.extend(symbol(*glyph, &at, scale, item.muted.contains(glyph))),
        }
    }
    list
}

#[cfg(test)]
#[path = "operation_symbol_tests.rs"]
mod tests;
