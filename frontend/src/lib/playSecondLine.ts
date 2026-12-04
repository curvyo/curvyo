// The play bar's second line (`0159` 20.3, `0161` UX 24.1). Pure, so the tests load it without a
// bundler.

/** The second line's text, `null` while the bar is one row: a plotter with clamps keeps it even
 * empty, so its height holds during a run; a CNC bar shows it only while it has text, its tool
 * line or "Removed: …" (UX review 2026-12 P2 21). */
export function playSecondLine(
  toolLine: string | null | undefined,
  material: { on: boolean; removed: string | null } | null | undefined,
): string | null {
  if (!material) return toolLine ?? null;
  const removed = material.on && material.removed ? material.removed : "";
  return toolLine || removed ? (toolLine ?? "") : null;
}
