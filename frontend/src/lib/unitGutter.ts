// The room a number field keeps free for its unit. Pure, so the tests load it without a bundler.

/** The right padding of an `EntryField` for `unit`: 52 px for a unit longer than two characters
 * ("mm/s", "mm/min"), as the laser's Speed field has, more for a longer word ("stitches/min",
 * 90 px: 6.5 px a character and 12 px of edge and gap), else the field's own default. */
export function unitGutter(unit: string): number | undefined {
  return unit.length > 2 ? Math.max(52, Math.ceil(12 + unit.length * 6.5)) : undefined;
}
