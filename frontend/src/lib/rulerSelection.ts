// Where the selection's extent falls on a ruler strip
// (`specs/0015-document-size-and-rulers` criteria 40 to 45). Pure, so the tests load it
// without a bundler.

/** The selection's span along one strip, CSS px from the strip's start. */
export interface SelectionSpan {
  /** The span's start and end, clamped into the strip. */
  start: number;
  end: number;
  /** Whether the real edge is on the strip (not clamped), so its edge tick is drawn. */
  startEdge: boolean;
  endEdge: boolean;
}

/**
 * The span of `extent` (`[minX, minY, maxX, maxY]` in document mm, empty for no selection) on
 * the horizontal or vertical strip, or `null` when nothing is selected or the extent lies wholly
 * off the strip. `originMm` is the document value at the strip's start (the view origin),
 * `scale` CSS px per mm, `length` the strip's CSS length. The strips are axis-aligned, so only
 * the min and max of the axis matter, whatever the page corner the labels count from.
 */
export function selectionSpan(
  extent: ArrayLike<number>,
  horizontal: boolean,
  originMm: number,
  scale: number,
  length: number,
): SelectionSpan | null {
  if (extent.length < 4) return null;
  const [low, high] = horizontal ? [extent[0], extent[2]] : [extent[1], extent[3]];
  const first = (low - originMm) * scale;
  const last = (high - originMm) * scale;
  if (!Number.isFinite(first) || !Number.isFinite(last) || last < 0 || first > length) {
    return null;
  }
  return {
    start: Math.max(0, first),
    end: Math.min(length, last),
    startEdge: first >= 0,
    endEdge: last <= length,
  };
}
