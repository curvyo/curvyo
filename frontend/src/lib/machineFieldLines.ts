// The Machines tab's body lines (UX unify 4.3): which number fields share a row as a 112 px
// pair. Pure, so the tests load it without a bundler.

import type { MachineField } from "./machinesView.ts";

/** One body line: a field alone (228 px), or a pair (112 px each). */
export type MachineFieldLine = { fields: MachineField[]; width: 112 | 228 };

/** The pairs of 4.3: Width and Height (laser, matless plotter, CNC), and a CutcutGo machine's
 * Tool up Z and Tool down Z (`0159` UX 24.1, C40). The laser's Default power and
 * Default speed (the `0150` pair) stay on their own lines (Proposal): "Speed" and "mm/min" leave
 * about 20 px for the digits of a 112 px field. */
const PAIRS: readonly (readonly [string, string])[] = [
  ["width", "height"],
  ["tool_up_z", "tool_down_z"],
];

const editable = (field: MachineField | undefined) => field?.kind === "number" && field.greyed === undefined;

/** The fields in order, a pair of 4.3 on one line when both are editable numbers side by side. */
export function machineFieldLines(fields: readonly MachineField[]): MachineFieldLine[] {
  const lines: MachineFieldLine[] = [];
  for (let at = 0; at < fields.length; at += 1) {
    const field = fields[at];
    const next = fields[at + 1];
    const paired = PAIRS.some(([a, b]) => field.key === a && next?.key === b) && editable(field) && editable(next);
    if (paired && next) {
      lines.push({ fields: [field, next], width: 112 });
      at += 1;
    } else lines.push({ fields: [field], width: 228 });
  }
  return lines;
}
