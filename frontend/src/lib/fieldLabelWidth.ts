// The measured width of a field's inside label (`docs/ui-elements.md` §10).

/** The width of `label` in the label font at `px` (12 by default), px; 0 where nothing can
 * measure it (tests). */
export function fieldLabelWidth(label: string, px = 12): number {
  const context =
    typeof document === "undefined" ? null : document.createElement("canvas").getContext?.("2d");
  if (!context) {
    return 0;
  }
  context.font = `${px}px ${getComputedStyle(document.body).fontFamily}`;
  return context.measureText(label).width;
}
