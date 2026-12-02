// The room a number field keeps free for its unit. Pure, so the tests load it without a bundler.

import { fieldLabelWidth } from "./fieldLabelWidth.ts";

/** The size of an `EntryField` unit, px: the panel's fields draw it at the 14 px value size. */
export const UNIT_PX = 14;

/** The right padding of an `EntryField` for `unit`: where the unit can be measured, its width at
 * the 14 px it is drawn in, the 6 px edge and a fixed 4 px gap to the value (UX review 2026-12
 * P2 10, R1); else 52 px for a unit longer than two characters ("mm/s", "mm/min"), as the
 * laser's Speed field has, more for a longer word ("stitches/min", 90 px: 6.5 px a character and
 * 12 px of edge and gap), else the field's own default. */
export function unitGutter(unit: string): number | undefined {
  const measured = unit ? fieldLabelWidth(unit, UNIT_PX) : 0;
  if (measured > 0) return Math.ceil(measured + 6 + 4);
  return unit.length > 2 ? Math.max(52, Math.ceil(12 + unit.length * 6.5)) : undefined;
}
