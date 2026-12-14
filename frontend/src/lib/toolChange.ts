// The tool-change guide's model (`specs/3q0n` slice 7, `ux-notes.md` 11): which row is current,
// which button it carries and what the guide announces. Pure. The row texts and the failure words
// come from the editor's one string table (the wasm session), never from here (ADR bnmk decision
// 7); the state of every row is the connector's, from the controller's report.
import { type GuideRowState, type GuideView } from "./connectorText.ts";

/** One entry of the editor's string table. */
export interface RowText {
  row: string;
  label: string;
  chip: "Automatic" | "You";
}

/** The button the current row carries (`ux-notes.md` 11.6). */
/** `continue` is the changer's tool row: it confirms and resumes its hold in one press (13.5). */
export type RowButton = "confirm" | "measure" | "release" | "continue" | null;

/** A row as the guide draws it. */
export interface GuideRow {
  row: string;
  label: string;
  chip: "Automatic" | "You";
  state: GuideRowState;
  /** The first row that is not done: the machine works on it or it waits for you. */
  current: boolean;
  button: RowButton;
}

const RESUMES = ["measure", "release"];
const CONTINUES = ["tool_out_of_holder", "tool_in_holder"];

/** The rows of `view` with their texts; the current one carries its button for an owner. */
export function guideRows(view: GuideView, strings: RowText[], owner: boolean): GuideRow[] {
  const text = new Map(strings.map((t) => [t.row, t]));
  const open = view.rows.findIndex((r) => r.state === "waiting" || r.state === "failed");
  return view.rows.map((r, i) => {
    const t = text.get(r.row);
    const current = i === open;
    const you = t?.chip === "You";
    // Only a You row of the hold the job stands at takes a button, and only once the connector
    // offers the You rows (the controller stopped and shows no spindle).
    const button: RowButton =
      current && you && owner && view.offered && r.state === "waiting"
        ? RESUMES.includes(r.row)
          ? (r.row as "measure" | "release")
          : CONTINUES.includes(r.row)
            ? "continue"
            : "confirm"
        : null;
    return { row: r.row, label: t?.label ?? r.row, chip: t?.chip ?? "Automatic", state: r.state, current, button };
  });
}

/** The failures a Retry answers: the probe, the changer's sensor and an empty pocket; never a tool
 * that did not leave the spindle (S9-C10, S9-C11). */
const RETRY_CODES = ["probe_no_contact", "sensor_not_triggered", "pocket_empty"];

/** Whether the guide shows a failure that Retry answers. */
export function retryable(view: GuideView): boolean {
  return RETRY_CODES.includes(view.failure?.code ?? "");
}

/** The sentence a screen reader hears when a You row becomes current ("Waiting for you: ...");
 * `null` while an Automatic row works or nothing is offered (`ux-notes.md` 11.8). */
export function waitingForYou(rows: GuideRow[]): string | null {
  const current = rows.find((r) => r.current);
  return current !== undefined && current.chip === "You" && current.button !== null
    ? `Waiting for you: ${current.label}`
    : null;
}

/** The heading "Tool change 1 of 2" and "T2" of the change; `of` counts the job's changes. */
export function guideHeading(view: GuideView, of: number | null): { title: string; tool: string } {
  const n = view.change + 1;
  const title = view.reference ? "Reference tool" : of === null ? `Tool change ${n}` : `Tool change ${n} of ${of}`;
  return { title, tool: `T${view.tool}` };
}

/** What the app-level live regions say for a change of the guide's view (`ux-notes.md` 11.8):
 * polite once for the start and each time a You row becomes the current one, an alert once for a
 * failure and for the end. Automatic rows ticking say nothing. `failure` is the failure's first
 * line (the editor's words). */
export function announce(
  before: GuideView | null,
  after: GuideView | null,
  rows: (view: GuideView) => GuideRow[],
  failure: (view: GuideView) => string | null,
): { polite: string | null; alert: string | null } {
  if (after === null) return { polite: null, alert: before === null ? null : "Tool change ended" };
  const now = waitingForYou(rows(after));
  const began = before === null || before.change !== after.change || before.reference !== after.reference;
  const title = after.reference ? `Reference tool, T${after.tool}` : `Tool change ${after.change + 1}, T${after.tool}`;
  const was = before === null || began ? null : waitingForYou(rows(before));
  const polite = began ? (now === null ? title : `${title}. ${now}`) : now !== null && now !== was ? now : null;
  const failed = after.failure?.code;
  const alert = failed !== undefined && failed !== before?.failure?.code ? failure(after) : null;
  return { polite, alert };
}
