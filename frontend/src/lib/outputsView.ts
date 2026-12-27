// The Outputs group of the Machine pane's Settings tab (`specs/bkdk-canonical-machine-interface`
// slice 2, `ux-notes.md` 7): the session's view of it, the texts of a row and the entries the
// add and edit line make. The rules (which control, which cause, what a config refuses) are the
// session's; this module only words them.

/** One row, as `machine_outputs_json` sends it. */
export interface OutputRow {
  output: number;
  name: string;
  /** The name the group shows: the name, else "Output 2". */
  title: string;
  /** The value in words: "On", "Off", "40 %", "Unknown". */
  shown: string;
  kind: "digital" | "analog";
  target: "hook" | "pin";
  hook: string;
  pin: number | null;
  safe: number | null;
  timing: "Between moves" | "With the motion";
  air: boolean;
  control: "switch" | "level" | "none";
  value: number | null;
  greyed?: string;
  failure?: string;
}

/** The group, `null` while it is not shown. */
export interface OutputsView {
  connector: string;
  owner: boolean;
  rows: OutputRow[];
  add_greyed?: string;
  /** Why Edit and Delete are greyed on every row. */
  edit_greyed?: string;
  /** Why the Pin cell of the add and edit line is greyed. */
  pin_greyed?: string;
  free_hooks: string[];
  write?: { state: "writing" | "invalid" | "changed" | "lost"; text?: string };
}

/** The name of a row: its own, else "Output 2" (the session's words). */
export function outputName(row: OutputRow): string {
  return row.title;
}

/** The count beside the heading: "workshop-pi · 3". */
export function outputsCount(view: OutputsView): string {
  return `${view.connector} · ${view.rows.length}`;
}

/** Line 2 of a row: "Hook relay · Between moves · Safe off", "Pin 3 · With the motion". */
export function outputDetail(row: OutputRow): string {
  if (row.target === "pin") return `Pin ${row.pin ?? 0} · ${row.timing}`;
  const safe = row.kind === "digital" ? (row.safe === 0 ? "Safe off" : "Safe on") : `Safe ${row.safe ?? 0} %`;
  return `Hook ${row.hook} · ${row.timing} · ${safe}`;
}

/** The Hook strip of the edit line: the free hooks, the hook the row stores (it drives it, so it is
 * not free) and the one picked now, each once. */
export function hookStrip(view: OutputsView, stored: string, picked: string): string[] {
  return [...new Set([...view.free_hooks, stored, picked].filter((id) => id !== ""))];
}

/** The two-line tooltip of a greyed cell: its name, then the cause (`design-system.md`). */
export function greyedTip(name: string, cause: string | null): string {
  return cause === null ? "" : `${name}\n${cause}`;
}

/** The output a focus goes to after row `output` was deleted: the next row's, else the previous
 * row's, else `null` for "Add output" (`ux-notes.md` 7.10). */
export function focusAfterDelete(rows: readonly OutputRow[], output: number): number | null {
  const at = rows.findIndex((r) => r.output === output);
  if (at < 0) return null;
  return (rows[at + 1] ?? rows[at - 1])?.output ?? null;
}

/** The lowest output number no row holds, from 1. */
export function lowestUnused(rows: readonly OutputRow[]): number {
  for (let n = 1; n <= 999; n += 1) {
    if (!rows.some((r) => r.output === n)) return n;
  }
  return 999;
}

/** What the add and edit line holds. */
export interface OutputForm {
  name: string;
  number: string;
  kind: "digital" | "analog";
  target: "hook" | "pin";
  hook: string;
  pin: string;
  safe: string;
}

/** The form of a new row: the lowest unused number, a digital hook output on the first free hook. */
export function newForm(view: OutputsView): OutputForm {
  return {
    name: "",
    number: String(lowestUnused(view.rows)),
    kind: "digital",
    target: "hook",
    hook: view.free_hooks[0] ?? "",
    pin: "0",
    safe: "0",
  };
}

/** The form of row `row`. */
export function formOf(row: OutputRow): OutputForm {
  return {
    name: row.name,
    number: String(row.output),
    kind: row.kind,
    target: row.target,
    hook: row.hook,
    pin: String(row.pin ?? 0),
    safe: String(row.safe ?? 0),
  };
}

/** The config entry of a form; the connector's checks name a field that does not fit. */
export function entryOf(form: OutputForm): Record<string, unknown> {
  const entry: Record<string, unknown> = {
    output: Number(form.number),
    kind: form.kind,
    target:
      form.target === "pin"
        ? { pin: { number: Number(form.pin) } }
        : { hook: { id: form.hook, safe: form.kind === "digital" ? (Number(form.safe) > 0 ? 100 : 0) : Number(form.safe) } },
  };
  if (form.name !== "") entry.name = form.name;
  return entry;
}

/** The words of a failed write, `null` while it is on its way or fine. `verb` is the act that
 * failed ("Not saved", "Not deleted"): it leads the sentence (`ux-notes` 7.5). */
export function outputsFailure(view: OutputsView, verb?: string): string | null {
  const lead = (text: string) => (verb === undefined ? text : `${verb}: ${text}`);
  switch (view.write?.state) {
    case "invalid":
      return lead(view.write.text || "Refused");
    case "changed":
      return "Changed by another owner. Nothing was stored.";
    case "lost":
      return `${verb ?? "Not saved"}: Connection lost`;
    default:
      return null;
  }
}

/** The failure of a write of the `outputs` key the Settings tab holds when the group is gone (the
 * link was lost): "Not saved: Connection lost"; `null` for any other write. */
export function lostOutputsWrite(write: { key: string; state: string } | null, verb = "Not saved"): string | null {
  return write !== null && write.key === "outputs" && write.state === "lost" ? `${verb}: Connection lost` : null;
}

/** The 0 to 100 check of a typed level: `null` when it fits, else the words under the field. */
export function levelRefusal(typed: string): string | null {
  const n = Number(typed);
  return typed.trim() === "" || !Number.isInteger(n) || n < 0 || n > 100 ? "0 to 100" : null;
}

/** "Not switched: exit 1" for a hook's failure cause; the connector's own words after it ("error 20",
 * "the machine is busy"). */
export function notSwitched(cause: string): string {
  return `Not switched: ${cause}`;
}

/** The value a press on On or Off sends. */
export function switchValue(on: boolean): number {
  return on ? 100 : 0;
}
