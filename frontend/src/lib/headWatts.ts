// The watts line under an operation's Power (`specs/qg91-machine-heads` criterion 13,
// `ux-notes.md` 12.1): "16 W of 40 W", power x the active head's watts, in whole tenths of a watt.

/** Whole tenths of a watt as typed: "16", "2.5", "1,000". */
export function wattsText(tenths: number): string {
  const whole = Math.floor(tenths / 10).toLocaleString("en-US");
  const tenth = tenths % 10;
  return tenth === 0 ? whole : `${whole}.${tenth}`;
}

/** "16 W of 40 W" for `powerPct` % of a head of `headW` W, rounded to 0.1 W half up; `null`
 * without a power (a mixed Power) or without head watts (criterion 14). */
export function wattsLine(powerPct: number | null, headW: number | null | undefined): string | null {
  if (powerPct === null || headW === null || headW === undefined) return null;
  const power = Math.round(powerPct * 10);
  const head = Math.round(headW * 10);
  const tenths = Math.floor((power * head + 500) / 1000);
  return `${wattsText(tenths)} W of ${wattsText(head)} W`;
}
