// The Machines tab's body lines (UX unify 4.3): which number fields share a row as a 112 px
// pair. Pure, so the tests load it without a bundler.

import type { MachineField } from "./machinesView.ts";

/** One body line: a field alone (228 px), or a pair (112 px each). */
export type MachineFieldLine = { fields: MachineField[]; width: 112 | 228 };

/** The pairs of 4.3: Width and Height (laser, matless plotter, CNC), and a CutcutGo machine's
 * Tool up Z and Tool down Z (`0159` UX 24.1, C40), a CNC machine's Spindle min and max. The laser's Default power and
 * Default speed (the `0150` pair) stay on their own lines (Proposal): "Speed" and "mm/min" leave
 * about 20 px for the digits of a 112 px field. */
const PAIRS: readonly (readonly [string, string])[] = [
  ["width", "height"],
  ["tool_up_z", "tool_down_z"],
  // `specs/hhhm-cnc-materials` criterion 10: a CNC machine's spindle range.
  ["spindle_min_rpm", "spindle_max_rpm"],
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

/** The words of the corner pick (UX review 2026-12 P1 2): a built-in shows them, not the id. */
export const CORNER_NAMES: Readonly<Record<string, string>> = {
  top_left: "Top left",
  top_right: "Top right",
  bottom_left: "Bottom left",
  bottom_right: "Bottom right",
};

/** A plain value as the own body's controls word it: a corner's name, sentence-case On and Off,
 * and thousands separators in whole numbers ("12,000"). */
export function plainValue(value: string): string {
  const corner = CORNER_NAMES[value];
  if (corner) return corner;
  if (/^(on|off)$/i.test(value)) return value[0].toUpperCase() + value.slice(1).toLowerCase();
  if (/^\d{4,}$/.test(value)) return Number(value).toLocaleString("en-US");
  return value;
}

/** One line of a built-in's compact body: a label and its worded value with its unit. */
export type PlainLine = { key: string; label: string; value: string; greyed?: string };

/** A built-in's body as plain lines (customer 2026-11-29: rows stay unfolded, so a built-in is
 * compact): Width and Height on one "Size" line, each value worded by [`plainValue`]. */
export function plainLines(fields: readonly MachineField[]): PlainLine[] {
  const lines: PlainLine[] = [];
  const shown = (f: MachineField) => `${plainValue(f.value)}${f.unit && f.value ? ` ${f.unit}` : ""}`;
  for (let at = 0; at < fields.length; at += 1) {
    const field = fields[at];
    const next = fields[at + 1];
    if (field.key === "width" && next?.key === "height") {
      lines.push({ key: "size", label: "Size", value: `${plainValue(field.value)} × ${shown(next)}` });
      at += 1;
    } else lines.push({ key: field.key, label: field.label, value: shown(field), greyed: field.greyed });
  }
  return lines;
}

/** A built-in work area's line (UX review 2026-12 P3 27): the size alone when the name is it. */
export function areaLine(area: { name: string; width: string; height: string }): { name: string; size: string | null } {
  const size = `${area.width} × ${area.height} mm`;
  const same = area.name.replace(/\s*[x×]\s*/g, " × ").trim() === size;
  return { name: same ? size : area.name, size: same ? null : size };
}
