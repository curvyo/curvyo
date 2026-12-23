// The Tool step's state of the Continue bar (`specs/x0k2-continue-job` slice 3, ux-notes 2, 3, 8, 11;
// criteria 16 to 19): the rows of a measurement and how each press and refusal moves the run. Pure,
// so the tests load it without a bundler; the connector's row (`tool_need`) and the flow's own run
// are the only input.
import { controllerWord, type StatusMessage } from "./connectorText.ts";
import { type ListEntry, type ToolNeed } from "./jobList.ts";

/** The scenarios of the machine's tool-change description (`3q0n` slice 7). */
export type ChangeScenario = "manual" | "plate" | "sensor" | "plate_on_stock" | "changer";

/** The measurements the Tool step knows: A (the owner says Z is set), C (the fixed sensor), B and D
 * (a plate), and C of a job that stored no length (`sensor_new`), which needs a Z write before the
 * contact (adrs X7, 2026-12-23). No description, and a changer, which has no step of its own here, are A. */
export type ToolScenario = "manual" | "sensor" | "sensor_new" | "plate";

/** Whether the scenario measures with the fixed sensor. */
export function isSensor(scenario: ToolScenario): boolean {
  return scenario === "sensor" || scenario === "sensor_new";
}

export function scenarioOf(stored: ChangeScenario | undefined): ToolScenario {
  if (stored === "sensor") return "sensor";
  return stored === "plate" || stored === "plate_on_stock" ? "plate" : "manual";
}

/** One row of a measurement, in the guide's vocabulary (`3q0n` 11.2). */
export interface ToolRowDef {
  row: string;
  label: string;
  chip: "Automatic" | "You";
  /** The button of a You row that is current: Confirm, or Measure which does the work. */
  button: "Confirm" | "Measure" | null;
}

const Z_IS_SET: ToolRowDef = { row: "z_is_set", label: "Z is set", chip: "You", button: "Confirm" };
const MEASURE: ToolRowDef = { row: "measure", label: "Measure the tool", chip: "You", button: "Measure" };
const TOUCHED: ToolRowDef = { row: "probe_touched", label: "Probe touched", chip: "Automatic", button: null };

/** The rows a measurement has outside a change (ux-notes 11): no change-hold rows, no Release. */
export function toolRows(scenario: ToolScenario): ToolRowDef[] {
  if (scenario === "manual") return [Z_IS_SET];
  if (scenario === "sensor") return [MEASURE, TOUCHED];
  if (scenario === "sensor_new") return [Z_IS_SET, MEASURE, TOUCHED];
  return [
    { row: "clip_on", label: "Probe clip is on the tool", chip: "You", button: "Confirm" },
    { row: "plate_in_place", label: "Plate is in place", chip: "You", button: "Confirm" },
    MEASURE,
    TOUCHED,
    { row: "z_set", label: "Work Z set", chip: "Automatic", button: null },
    { row: "clip_off", label: "Probe clip is off", chip: "You", button: "Confirm" },
  ];
}

/** The refusal of a measured tool without a Z write or a contact since the stop (criterion 17). */
export const Z_NOT_SET = "Z not set since the stop";

/** What this flow knows of the measurement; kept for the entry (ux-notes 1, X29). */
export interface ToolRun {
  /** New tool (or Measure of a sensor job without a length) was pressed: the spindle holds the new tool. */
  pressed: boolean;
  /** How many rows are done. */
  done: number;
  /** The scenario the rows follow, fixed when the measurement began; `total` is its row count. */
  scenario: ToolScenario;
  total: number;
  /** The Measure press works: a path and a probe leg are under way. */
  measuring: boolean;
  /** The failed row's words ("Probe did not touch", "Z not set since the stop"). */
  failure: string | null;
}

export const NO_TOOL: ToolRun = { pressed: false, done: 0, scenario: "manual", total: 0, measuring: false, failure: null };

/** The scenario the rows of a measurement follow: a sensor job without a stored length is C with a
 * Z write first, whatever the description says (the connector's own definition of the need). */
export function scenarioFor(row: ListEntry, described: ToolScenario): ToolScenario {
  return row.tool_need === "length_missing" ? "sensor_new" : described;
}

/** How the step reads in the bar. */
export interface ToolStep {
  form: "same" | "need" | "rows" | "measured";
  /** The state word: "Same tool", the need's words, the current row's label, "Tool measured". */
  word: string;
  /** The button beside or in place: New tool, Measure, or the current row's. */
  button: "New tool" | "Measure" | "Confirm" | null;
  rows: ToolRowDef[];
  /** The index of the current row; the row count when all are done. */
  current: number;
}

/** The need's words and its button (ux-notes 2, 11): from `tool_need` alone, never from `restart_cause`. */
export function needWord(need: ToolNeed): { word: string; button: "New tool" | "Measure" } {
  return need === "stopped_at_change"
    ? { word: "Stopped at a tool change", button: "New tool" }
    : { word: TOOL_NOT_MEASURED, button: "Measure" };
}

/** Whether the measurement is finished: the `tool` field of `ContinueJob` says `measured`. */
export function isMeasured(run: ToolRun): boolean {
  return run.pressed && run.done >= run.total;
}

/** The step for `row`; `null` on a laser or a job without a tool (criterion 18). */
export function toolStep(row: ListEntry, mill: boolean, run: ToolRun): ToolStep | null {
  if (!mill) return null;
  const rows = toolRows(run.pressed ? run.scenario : "manual");
  if (!run.pressed) {
    if (row.tool_need == null) return { form: "same", word: "Same tool", button: "New tool", rows, current: 0 };
    const need = needWord(row.tool_need);
    return { form: "need", word: need.word, button: need.button, rows, current: 0 };
  }
  if (isMeasured(run)) return { form: "measured", word: "Tool measured", button: null, rows, current: rows.length };
  const current = rows[run.done];
  const word = run.measuring ? "Measuring" : (run.failure ?? current?.label ?? "Tool not measured");
  return { form: "rows", word, button: current?.button ?? null, rows, current: run.done };
}

/** Start's greyed cause from the Tool step: "Measuring" while the probe works, "Tool not
 * measured" until the last row is done; "Same tool" never greys Start (criterion 16). */
export function toolStartCause(row: ListEntry, mill: boolean, run: ToolRun): string | null {
  if (!mill) return null;
  if (!run.pressed) return row.tool_need == null ? null : "Tool not measured";
  if (isMeasured(run)) return null;
  return run.measuring ? "Measuring" : "Tool not measured";
}

/** New tool or Measure pressed: the measurement starts at its first row. */
export function begin(scenario: ToolScenario): ToolRun {
  return { pressed: true, done: 0, scenario, total: toolRows(scenario).length, measuring: false, failure: null };
}

/** A You row was confirmed: the next one. A confirm of a row that is not current changes nothing. */
export function confirmed(run: ToolRun, row: string): ToolRun {
  if (!run.pressed || run.measuring || toolRows(run.scenario)[run.done]?.row !== row) return run;
  return { ...run, done: run.done + 1, failure: null };
}

/** The Measure press began; the path and the probe are under way. */
export function measuring(run: ToolRun): ToolRun {
  return { ...run, measuring: true, failure: null };
}

/** The probe touched (and for a plate, the work Z was set): `rows` more rows are done. */
export function touched(run: ToolRun, rows: number): ToolRun {
  return { ...run, measuring: false, done: run.done + rows, failure: null };
}

/** A leg that ended without a contact: the row fails with its words and Retry takes the same press. */
export function failed(run: ToolRun, text: string): ToolRun {
  return { ...run, measuring: false, failure: text };
}

/** Stop, an alarm or a lost connection during a measurement (criterion 19): the result is discarded
 * and the measurement starts again at its first row; it never falls back to "Same tool", because
 * the spindle holds the new tool now. A run that was not pressed is untouched. */
export function interrupted(run: ToolRun): ToolRun {
  if (!run.pressed || (run.done === 0 && !run.measuring && run.failure === null)) return run;
  return { ...run, done: 0, measuring: false, failure: null };
}

/** The connector refused Start with `word`: the step returns to its first row in the failed look with
 * the connector's own words (criterion 17). */
export function refused(run: ToolRun, word: string): ToolRun {
  return { ...run, pressed: true, done: 0, measuring: false, failure: word };
}

/** "Z not set since the stop": the step returns to its first row ("Z is set" of scenario A). */
export function zNotSet(run: ToolRun): ToolRun {
  return refused(run, Z_NOT_SET);
}

/** The refusals that bring the Tool step back (the connector's words): no Z proof, and the stop at
 * a change or the missing measurement the connector still sees when its proof did not come. */
export function refusesTool(cause: string): boolean {
  return cause === Z_NOT_SET || cause === STOPPED_AT_CHANGE || cause === TOOL_NOT_MEASURED;
}

/** The words of a job whose tool length was not measured. */
export const TOOL_NOT_MEASURED = "Tool not measured";

/** What the Entry group reads while the stop at a tool change waits for the measurement. */
export const STOPPED_AT_CHANGE = "Stopped at a tool change";

/** Whether the Entry group waits: a stop at a change and no finished measurement (X30). */
export function entryWaits(row: ListEntry, measured: boolean): boolean {
  return row.tool_need === "stopped_at_change" && !measured;
}

/** Whether the connector has not released an entry for a stop at a change yet: its proof of the
 * measurement (a Z write or a contact since the stop) comes before `entry_points` do, so the Entry
 * group keeps waiting even when the flow's own rows are done. */
export function pointsPending(row: ListEntry): boolean {
  return row.tool_need === "stopped_at_change" && (row.entry_points ?? []).length === 0;
}

/** Why the Tool step's buttons are greyed, `null` when they press: the connection, then the
 * machine moving (a measurement's own jog is the busy button, not a cause). */
export function toolPressCause(lost: boolean, status: StatusMessage | null | undefined): string | null {
  if (lost) return "Connection lost";
  if (status === null || status === undefined) return "No position from the machine";
  const word = controllerWord(status);
  if (word !== null) return `Controller state: ${word}`;
  const name = status.state.name;
  return name === "Idle" || name === "Done" || name === "Ready" ? null : "Machine is moving";
}

/** How a row's button reads: a failed Measure is "Retry probe" in the bar and in the footer alike. */
export function rowButtonText(row: ToolRowDef, failure: string | null): { text: string; retry: boolean } {
  const retry = row.row === "measure" && failure !== null;
  return { text: retry ? "Retry probe" : (row.button ?? ""), retry };
}

/** The row text of the footer's "Tool measurement" list, for a screen reader. */
export function rowStateWord(index: number, run: ToolRun): "done" | "failed" | "waiting" {
  if (index < run.done) return "done";
  return index === run.done && run.failure !== null ? "failed" : "waiting";
}

/** The legs and bounds of a Measure press as the session computed them from the stored description. */
export interface MeasureLegs {
  legs: { x?: number; y?: number; z?: number; feed: number }[];
  maxTravel: number;
  feed: number;
  /** A plate's thickness: the work Z the contact is set to (scenarios B and D). */
  thickness: number | null;
  /** The work system that Z is written to. */
  system: string;
}

/** The session's answer for a Measure press: the legs, or the words of why there are none. */
export function measureOf(json: string): MeasureLegs | { error: string } {
  try {
    const out = JSON.parse(json) as {
      legs?: MeasureLegs["legs"];
      max_travel?: number;
      probe_feed?: number;
      thickness?: number | null;
      system?: string;
      error?: string | null;
    } | null;
    if (out === null) return { error: "Not available" };
    if (typeof out.error === "string") return { error: out.error };
    if (out.legs === undefined || out.max_travel === undefined || out.probe_feed === undefined) return { error: "Not available" };
    return { legs: out.legs, maxTravel: out.max_travel, feed: out.probe_feed, thickness: out.thickness ?? null, system: out.system ?? "G54" };
  } catch {
    return { error: "Not available" };
  }
}
