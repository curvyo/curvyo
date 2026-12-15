// The room a number field keeps free at its right edge for the unit (`docs/ui-elements.md` §10).

/** Air between the value and the unit, px. */
const AIR = 4;

/**
 * The right padding of a field with `unit`, px: the caller's `unitPx` (32 for two or more
 * characters, 24 for one by default), and for a unit of two or more characters at least its
 * measured width (`measured`, 0 where nothing can measure it) plus its distance from the edge and
 * the air, so "mm/min" or "mm/s²" never runs under the value.
 */
export function unitRoom(unit: string, unitPx: number | undefined, unitRight: number, measured: number): number {
  const base = unitPx ?? (unit.length > 1 ? 32 : 24);
  return unit.length > 1 ? Math.max(base, Math.ceil(measured + unitRight + AIR)) : base;
}

/** True for a plain positive number as typed in the machine pane ("1,500", "0.5"); the pane's
 * fields send the text on and use this for the answer to the field. */
export function isPositiveNumber(text: string): boolean {
  return /^[0-9][0-9,]*\.?[0-9]*$/.test(text.trim()) && Number(text.replace(/,/g, "")) > 0;
}
