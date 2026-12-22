// Scrolling a list so that one item is in view with the least movement (`specs/yccg-cloud` c1 UX
// pass 2, N3: Save to cloud's preselected workspace). Pure and free of imports so the node tests
// run it.

/** The new `scrollTop` of a list `viewHeight` high, now scrolled to `scrollTop`, so that the item
 * from `itemTop` (measured in the list's content) and `itemHeight` high is fully in view; the
 * same value when it already is, and the item's top when it is taller than the list. */
export function scrollTopToShow(scrollTop: number, viewHeight: number, itemTop: number, itemHeight: number): number {
  if (itemHeight >= viewHeight || itemTop < scrollTop) {
    return Math.max(0, itemTop);
  }
  const itemBottom = itemTop + itemHeight;
  return itemBottom > scrollTop + viewHeight ? itemBottom - viewHeight : scrollTop;
}
