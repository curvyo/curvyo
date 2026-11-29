/**
 * Canvas cursors for the Select tool's transform handles
 * (`specs/0005-object-transform/specification.md`, UX notes, "Cursor
 * feedback"). `curvyo-editor-wasm`'s `cursor_hint()` returns a plain
 * string; this turns it into a CSS `cursor` value — all the geometry
 * (which handle, which angle) is decided in Rust, nothing here.
 *
 * - `"resize:<deg>"`: one custom double-headed-arrow image, rotated live
 *   to `<deg>` (clockwise from horizontal) so it points the way the
 *   handle will actually move the shape, with the nearest of the four
 *   built-in resize cursors as the fallback for platforms that ignore
 *   custom cursor images.
 * - `"rotate"`: a circular-arrow image that never rotates (all eight
 *   rotate handles, `object-transform-refinements`).
 * - `"skew:<deg>"`: two opposed parallel arrows, rotated live like the
 *   resize cursor (the box rotation for the top and bottom handles, plus 90°
 *   for left and right), with `ew-resize`/`ns-resize` as the fallback.
 * - `"move"`: the built-in `move` cursor (the centre handle).
 * - `"pointer"`: the built-in `pointer` cursor, hovering and dragging a
 *   parameter handle (`specs/0009-unified-object-editing/` criterion 5): not a
 *   resize or move cursor, so it does not promise one.
 * - `"crosshair"`: the built-in crosshair, a marquee armed or running
 *   (`specs/0014-advanced-selection/`).
 * - `"lasso"`: an arrow with a dashed squiggle trailing from its lower right,
 *   a lasso armed or running, or Alt held over the canvas (the next press
 *   arms one); hotspot at the arrow tip, `crosshair` where custom cursor
 *   images are ignored.
 * - `"wait"`: the built-in `wait` cursor, from the release of a heavy gesture
 *   until its commit is presented (`specs/0019-multi-object-transform/`
 *   criteria 28, 46, 49).
 * - `"eyedropper"`: a pipette with its tip as the hotspot, picking a colour
 *   from the drawing (`specs/0017-style-panel-rework`).
 * - `"locked"`: the pointer arrow with a padlock at its lower right, over a
 *   locked object that a press passes through (`specs/0050-layers-and-objects-panel`
 *   criterion 20); hotspot at the arrow tip, `not-allowed` where custom cursor
 *   images are ignored.
 * - `"pick-carrier"`: the pointer arrow with the On path glyph at its lower right, pick mode of
 *   text on path (`specs/0080-text-on-path` UX notes §2); hotspot at the arrow tip, `crosshair`
 *   where custom cursor images are ignored.
 * - anything else: no override (the tool's normal cursor).
 */

const SIZE = 24;
/** Lucide's `Eraser` outline (24 unit grid). */
/** Lucide `Shapes`, its triangle (the square and circle are drawn as elements). */
const SHAPES_GLYPH = "M8.3 10a.7.7 0 0 1-.626-1.079L11.4 3a.7.7 0 0 1 1.198-.043L16.3 8.9a.7.7 0 0 1-.572 1.1Z";
const ERASER_GLYPH =
  "m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21M22 21H7M5 11l9 9";
/** Lucide's `Scissors` outline (24 unit grid): the Segment eraser (slice 3, UX notes 12.6). */
const SCISSORS_GLYPH =
  "M9 6a3 3 0 1 1-6 0 3 3 0 0 1 6 0M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0M20 4 8.12 15.88M14.47 14.48 20 20M8.12 8.12 12 12";
const HOTSPOT = SIZE / 2;

/** An SVG drawn white-under-black so it reads on any background. */
function svgCursor(inner: string, hotspotFallback: string): string {
  const svg =
    `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
    inner +
    `</svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") ${HOTSPOT} ${HOTSPOT}, ${hotspotFallback}`;
}

/** Draws `d` twice: a thick white halo, then a thin black stroke. */
function outlined(d: string): string {
  const common = `d="${d}" fill="none" stroke-linecap="round" stroke-linejoin="round"`;
  return (
    `<path ${common} stroke="white" stroke-width="4"/>` +
    `<path ${common} stroke="black" stroke-width="1.5"/>`
  );
}

const DOUBLE_ARROW = "M4 12 H20 M4 12 L8 8.5 M4 12 L8 15.5 M20 12 L16 8.5 M20 12 L16 15.5";
/** Two opposed parallel arrows: the upper one points right, the lower left. */
const SHEAR_ARROWS =
  "M4 9 H20 M20 9 L16.5 6 M20 9 L16.5 12 M20 15 H4 M4 15 L7.5 12 M4 15 L7.5 18";
const CIRCULAR_ARROW = "M17.5 8 A7 7 0 1 0 19 12.5 M17.5 8 L17.5 3.5 M17.5 8 L13 8";
/** The pointer arrow, tip at (3, 3). */
const POINTER_ARROW = "M3 3 L3 17 L7 13 L10 20 L12.5 19 L9.5 12 L15 12 Z";
/** A short wavy trail from the arrow's lower right: the dashed line the maker
 * is about to draw. */
const LASSO_TRAIL = "M13 18 C15 14 17 14 18 17 C19 20 21 20 22.5 16";

/** The pipette glyph, tip at (2, 22). */
const EYEDROPPER =
  "m2 22 1-1h3l9-9 M3 21v-3l9-9 M15 6 l3.4-3.4a2.1 2.1 0 1 1 3 3L18 9l.4.4a2.1 2.1 0 1 1-3 3l-3.8-3.8a2.1 2.1 0 1 1 3-3l.4.4Z";

/** A padlock at the lower right: the body and the shackle. */
const PADLOCK_BODY = "M13.5 16.5h8v6h-8z";
const PADLOCK_SHACKLE = "M15.5 16.5v-2a2 2 0 0 1 4 0v2";

/** The On path glyph at 10px at the arrow's lower right: an arc with a "T" on its apex. */
const ON_PATH_MARK = "M12.5 22 Q17 15 21.5 22 M17 18.5V13.5M15 13.5h4";

/** The built-in resize cursor nearest to a double arrow at `degrees`. */
export function nearestBuiltInResizeCursor(degrees: number): string {
  const normalized = ((degrees % 180) + 180) % 180;
  if (normalized < 22.5 || normalized >= 157.5) {
    return "ew-resize";
  }
  if (normalized < 67.5) {
    return "nwse-resize";
  }
  if (normalized < 112.5) {
    return "ns-resize";
  }
  return "nesw-resize";
}

/** Parses a `cursor_hint()` string into a CSS cursor, or `undefined` for
 * "leave the tool's normal cursor alone". */
export function cursorForHint(hint: string): string | undefined {
  if (hint === "rotate") {
    return svgCursor(outlined(CIRCULAR_ARROW), "grab");
  }
  if (hint === "move") {
    return "move";
  }
  if (hint === "pick-carrier") {
    const arrow =
      `<path d="${POINTER_ARROW}" fill="white" stroke="white" stroke-width="3" stroke-linejoin="round"/>` +
      `<path d="${POINTER_ARROW}" fill="white" stroke="black" stroke-width="1.2" stroke-linejoin="round"/>`;
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
        arrow +
        outlined(ON_PATH_MARK) +
        `</svg>`,
    )}") 3 3, crosshair`;
  }
  if (hint === "crosshair") {
    return "crosshair";
  }
  if (hint === "pencil-shapes") {
    // Shape mode (`specs/0158-pen-display` UX notes 14.2): a 24 px crosshair, 1 px black over a
    // white halo, hotspot at the centre, and a 12 px Lucide `Shapes` badge at its lower right.
    const cross = (stroke: string, width: number) =>
      `<path d="M12 3v18M3 12h18" stroke="${stroke}" stroke-width="${width}" fill="none"/>`;
    const badge = (stroke: string, width: number) =>
      `<g transform="translate(14 14) scale(0.5)" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round">` +
      `<path d="${SHAPES_GLYPH}"/><rect x="3" y="14" width="7" height="7" rx="1"/><circle cx="17.5" cy="17.5" r="3.5"/></g>`;
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE + 2}" height="${SIZE + 2}" viewBox="0 0 ${SIZE + 2} ${SIZE + 2}">` +
        cross("white", 3) +
        cross("black", 1) +
        badge("white", 5) +
        badge("black", 2) +
        `</svg>`,
    )}") 12 12, crosshair`;
  }
  if (hint === "pencil-eraser" || hint === "pencil-eraser-segment") {
    // The Pencil's eraser end (`specs/0158-pen-display` UX notes §5): a 16 px circle, the 8 px
    // hit reach as its radius, 1 px black over a white halo, and a 12 px eraser at its lower
    // right; the hotspot is the centre.
    const ring =
      `<circle cx="9" cy="9" r="8" fill="none" stroke="white" stroke-width="3"/>` +
      `<circle cx="9" cy="9" r="8" fill="none" stroke="black" stroke-width="1"/>`;
    // Segment mode carries Lucide's `Scissors` instead (`specs/0158-pen-display` UX notes 12.6).
    const glyph = hint === "pencil-eraser-segment" ? SCISSORS_GLYPH : ERASER_GLYPH;
    const eraser =
      `<g transform="translate(14 14) scale(0.5)" fill="none" stroke-linecap="round" stroke-linejoin="round">` +
      `<path d="${glyph}" stroke="white" stroke-width="5"/>` +
      `<path d="${glyph}" stroke="black" stroke-width="2"/></g>`;
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE + 2}" height="${SIZE + 2}" viewBox="0 0 ${SIZE + 2} ${SIZE + 2}">` +
        ring +
        eraser +
        `</svg>`,
    )}") 9 9, crosshair`;
  }
  if (hint === "arrow") {
    // The pick mode of Box from path: the arrow, not the placing tools' crosshair (`0149`).
    return "default";
  }
  if (hint === "lasso") {
    // An arrow with a dashed squiggle trailing from its lower right: the
    // dashes echo the 4 / 3 line a lasso draws. Hotspot at the arrow tip.
    const trail = (stroke: string, width: number) =>
      `<path d="${LASSO_TRAIL}" fill="none" stroke="${stroke}" stroke-width="${width}" stroke-dasharray="3 2.5" stroke-linecap="butt"/>`;
    const arrow =
      `<path d="${POINTER_ARROW}" fill="white" stroke="white" stroke-width="3" stroke-linejoin="round"/>` +
      `<path d="${POINTER_ARROW}" fill="white" stroke="black" stroke-width="1.2" stroke-linejoin="round"/>`;
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
        trail("white", 4) +
        trail("black", 1.5) +
        arrow +
        `</svg>`,
    )}") 3 3, crosshair`;
  }
  if (hint === "locked") {
    const arrow =
      `<path d="${POINTER_ARROW}" fill="white" stroke="white" stroke-width="3" stroke-linejoin="round"/>` +
      `<path d="${POINTER_ARROW}" fill="white" stroke="black" stroke-width="1.2" stroke-linejoin="round"/>`;
    const lock =
      `<path d="${PADLOCK_SHACKLE}" fill="none" stroke="white" stroke-width="3.5"/>` +
      `<path d="${PADLOCK_BODY}" fill="black" stroke="white" stroke-width="2" stroke-linejoin="round"/>` +
      `<path d="${PADLOCK_SHACKLE}" fill="none" stroke="black" stroke-width="1.5"/>`;
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 ${SIZE} ${SIZE}">` +
        arrow +
        lock +
        `</svg>`,
    )}") 3 3, not-allowed`;
  }
  if (hint === "pointer") {
    return "pointer";
  }
  if (hint === "wait") {
    return "wait";
  }
  if (hint === "eyedropper") {
    // The pipette, black with a white casing; the hotspot is its tip at the
    // lower left (`specs/0017-style-panel-rework` UX notes, section 5).
    return `url("data:image/svg+xml,${encodeURIComponent(
      `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}" viewBox="0 0 24 24">` +
        outlined(EYEDROPPER) +
        `</svg>`,
    )}") 2 22, crosshair`;
  }
  if (hint.startsWith("skew:")) {
    const degrees = Number.parseFloat(hint.slice("skew:".length));
    if (!Number.isFinite(degrees)) {
      return undefined;
    }
    const rotated = `<g transform="rotate(${degrees} ${HOTSPOT} ${HOTSPOT})">${outlined(SHEAR_ARROWS)}</g>`;
    // A built-in fallback by the nearest axis: along x, else along y.
    const normalized = ((degrees % 180) + 180) % 180;
    const fallback = normalized < 45 || normalized >= 135 ? "ew-resize" : "ns-resize";
    return svgCursor(rotated, fallback);
  }
  if (hint.startsWith("resize:")) {
    const degrees = Number.parseFloat(hint.slice("resize:".length));
    if (!Number.isFinite(degrees)) {
      return undefined;
    }
    const rotated = `<g transform="rotate(${degrees} ${HOTSPOT} ${HOTSPOT})">${outlined(DOUBLE_ARROW)}</g>`;
    return svgCursor(rotated, nearestBuiltInResizeCursor(degrees));
  }
  return undefined;
}
