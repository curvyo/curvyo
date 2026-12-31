/**
 * The one decoder of the output group's, the play bar's and the ring labels' JSON
 * (`specs/0029-laser-job-preview-and-output`; UX notes sections 5 and 6): `curvyo-editor-wasm/src/session/output/view_json.rs` and
 * `play.rs` build it, and every field is checked here at runtime. No cast: a value of the wrong
 * shape decodes to `null`, and the tab shows nothing rather than a guess. The Rust contract test
 * reads the same fixtures (`curvyo-editor-wasm/tests/fixtures/output_view/`).
 */
import { asId, type OperationId } from "./operationsView.ts";

/** The Start values, as the session stores them (`set_start`). */
export type StartValue = "machine_origin" | "head_position" | "home_then_origin" | "stored_point" | "user_origin";
const START_VALUES: readonly StartValue[] = [
  "machine_origin",
  "head_position",
  "home_then_origin",
  "stored_point",
  "user_origin",
];

/** The nine anchors in grid order (rows top to bottom), as the session stores them (`set_anchor`). */
export const ANCHOR_KEYS = [
  "top_left",
  "top_centre",
  "top_right",
  "left_middle",
  "centre",
  "right_middle",
  "bottom_left",
  "bottom_centre",
  "bottom_right",
] as const;
export type AnchorKey = (typeof ANCHOR_KEYS)[number];

/** The words of each anchor (`specs/0140-laser-positioning` `ux-notes.md` LP21). */
export const ANCHOR_NAMES: Record<AnchorKey, string> = {
  top_left: "Top left",
  top_centre: "Top centre",
  top_right: "Top right",
  left_middle: "Left middle",
  centre: "Centre",
  right_middle: "Right middle",
  bottom_left: "Bottom left",
  bottom_centre: "Bottom centre",
  bottom_right: "Bottom right",
};

/** The Anchor cell the focus moves to for `key` from cell `index` (LP23): the arrows by the 3 x 3
 * layout without wrapping (`index` itself at an edge), Home the first and End the last; `null` for
 * a key that is not the grid's. */
export function anchorFocusTarget(index: number, key: string): number | null {
  const col = index % 3;
  const row = Math.floor(index / 3);
  switch (key) {
    case "ArrowLeft":
      return col > 0 ? index - 1 : index;
    case "ArrowRight":
      return col < 2 ? index + 1 : index;
    case "ArrowUp":
      return row > 0 ? index - 3 : index;
    case "ArrowDown":
      return row < 2 ? index + 3 : index;
    case "Home":
      return 0;
    case "End":
      return ANCHOR_KEYS.length - 1;
    default:
      return null;
  }
}

/** One point of the Start point pick; `note` is "Profile" or "Page". */
export interface StartPointOption {
  name: string;
  note: string;
}

/** The point pick under Start while Stored point is picked (LP19, LP20). */
export interface StartPointView {
  options: StartPointOption[];
  /** The linked option, `null` when the point is gone ("Point missing"). */
  selected: number | null;
  missing: boolean;
  /** "Work offset unknown, taken as 0." for a profile point without a reported work offset. */
  notice: string | null;
}

/** The Anchor row: the pressed anchor, `null` while none is pressed (LP21). */
export interface AnchorView {
  pressed: AnchorKey | null;
}

/** One option of the Start pick. */
export interface StartOption {
  value: StartValue;
  label: string;
}

/** The Start pick (criterion 38): one value, three plain options, never greyed. */
export interface StartView {
  /** `null` while the stored value is damaged (criterion 4 e). */
  value: StartValue | null;
  /** The stored value is damaged: the job reads Machine origin, the pick shows "Damaged" and a
   * pick rewrites it. */
  damaged: boolean;
  options: StartOption[];
  /** The User origin row while User origin is picked, in bed mm (`specs/0118` W43); else `null`. */
  userOrigin: { x: number; y: number } | null;
  /** The point pick while Stored point is picked; else `null`. */
  point: StartPointView | null;
  /** The Anchor row for Stored point, User origin and Head position; else `null`. */
  anchor: AnchorView | null;
}

/** Which pick a check that names the Start pick opens (LP20): the point pick while Stored point's
 * point is missing ("Start point is missing. Pick one above."), else the Start pick. */
export function startCheckPick(start: Pick<StartView, "point"> | null): "point" | "start" {
  return start?.point?.missing === true ? "point" : "start";
}

/** One material of the fixture jobs' pick. */
export interface FixtureOption {
  id: string;
  name: string;
  pickable: boolean;
  /** "No Score set" when not pickable. */
  note: string | null;
}

/** The fixture jobs' material pick, shown while a fixture job runs (UX 6.2). */
export interface FixturePick {
  material: string | null;
  name: string | null;
  options: FixtureOption[];
}

/** What a check's button does. */
export type CheckTarget =
  | { kind: "none" }
  | {
      kind: "items";
      ids: OperationId[];
      /** The operation whose row unfolds too (`specs/0123` criterion 48), or `null`. */
      unfold: OperationId | null;
    }
  | {
      kind: "operations";
      ids: OperationId[];
      /** The unfolded row's field the line focuses (`dither`, `lowest_power`; `specs/0123`
       * UX notes 4), `null` for the row itself. */
      focus: "dither" | "lowest_power" | null;
    }
  | { kind: "fixture_pick" }
  | { kind: "start_pick" }
  /** A CNC map warning's "line 412": the play slider moves to move `index` (`specs/0161` criterion 110). */
  | { kind: "move"; index: number };

/** One check line (criteria 4, 5; UX notes 6.4): `before`, the button, `after`. */
export interface Check {
  severity: "block" | "warn";
  text: string;
  before: string;
  button: string;
  after: string;
  count: number;
  target: CheckTarget;
  /** A trailing button that acts instead of navigating (`specs/qg91-machine-heads` criteria 19,
   * 20): "Scale power" or "Scale all" over these operations, or `0160` criterion 189's "Add
   * Lettering"; `null` on every other line. */
  action: CheckAction | null;
}

/** The acting button of a check line. */
export interface CheckAction {
  label: "Scale power" | "Scale all" | "Add Lettering";
  operations: OperationId[];
}

/** The total's fixture line (`specs/0103` criterion 17): the count is a button that selects the
 * fixtures of the running jobs. */
export interface FixtureLine {
  text: string;
  /** "1 fixture job". */
  button: string;
  /** " runs.". */
  after: string;
  ids: OperationId[];
}

/** The total's work line (`specs/0101` criterion 17): "Runs 3 operations, " then the button
 * "16 items" that selects the running items, then ".". */
export interface RunsLine {
  text: string;
  before: string;
  button: string;
  after: string;
}

/** The total (criterion 10). */
export interface Total {
  /** "About 9 min 51 s"; `null` where the format has no time (Design Space). */
  time: string | null;
  /** "Runs 3 operations, 16 items.", `null` when no work operation runs. */
  runs: RunsLine | null;
  /** "1 fixture job runs.", `null` when no fixture job runs. */
  fixtures: FixtureLine | null;
  lengths: string;
}

/** The Export button (criteria 1, 4, 27). */
export interface ExportButton {
  enabled: boolean;
  /** The first block's text while disabled. */
  tooltip: string | null;
  fileType: string;
  extension: string;
}

/** Why Send to machine is disabled (`0125` S2 to S5, S8; UX notes §3). */
export type SendCause =
  | "blocked"
  | "browser"
  | "format_not_spoken"
  | "not_paired"
  | "no_longer_paired"
  | "key_changed"
  | "no_machine"
  | "machine_removed"
  | "sending"
  | "list_full";
const SEND_CAUSES: readonly SendCause[] = [
  "blocked",
  "browser",
  "format_not_spoken",
  "not_paired",
  "no_longer_paired",
  "key_changed",
  "no_machine",
  "machine_removed",
  "sending",
  "list_full",
];

/** The Send to machine button, present only for a profile that names a connector (S1). */
export interface SendButton {
  enabled: boolean;
  cause: SendCause | null;
  /** The words of `blocked` (Export's text) and `format_not_spoken`. */
  text: string | null;
  profileId: string;
  address: string;
  /** The machine family's key, so the shell names no family (`specs/bjx3-safety-notices`). */
  family: string;
  /** A press also starts the job: the core's will-it-start rule over the last status (`0134`
   * SS9). */
  starts: boolean;
  /** Changes whenever the job a press would send changes (`0134` UX P15). */
  job: number;
}

/** The Reference marks row after the Start pick (`specs/x0k2-continue-job` criterion 35, ux-notes 18.2). */
export interface ReferenceMarksRow {
  /** The switch. */
  on: boolean;
  /** Why the job makes no marks while the switch is on ("No marks: Start is Head position"). */
  reason: string | null;
}

/** The output group at the end of the Operations tab of a laser page (UX notes 6.3). */
export interface OutputGroup {
  /** "Diode 10 W · GRBL[ · air assist]". */
  machine: string;
  /** The Start pick; `null` on a family page, which has none (ADR 0098 decision 3). */
  start: StartView | null;
  /** The Reference marks switch of a laser or CNC page; `null` on a family page. */
  referenceMarks: ReferenceMarksRow | null;
  /** The Page points block of a laser page (`specs/0140-laser-positioning` LP12); `null` elsewhere. */
  pagePoints: PagePointsView | null;
  checks: Check[];
  total: Total | null;
  export: ExportButton;
  /** `null` without a connector address on the profile. */
  send: SendButton | null;
  toolpathView: boolean;
  /** The Frame button (`specs/0118` 2b; a CNC page's, `specs/0161` 98); `null` on a plotter or
   * embroidery page. */
  frame: FrameButton | null;
  /** The Machine controls footer's control set (`specs/0161` criterion 95). */
  controls: "full" | "cnc" | "job";
  /** The fabric line of an embroidery page (`specs/0160` criterion 99); `null` without one. */
  fabric: string | null;
  /** A CNC job's tools while it uses two or more (`specs/0161` criteria 73, 74, 76). */
  tools: ToolOrder | null;
  /** A CNC page's Raise over fixtures switch (`specs/3q0n` S15-C7); `null` without a fixture. */
  raiseOver: boolean | null;
  /** The You rows the workholding adds before the machine's own rows at Start (S15-C6, S15-C10). */
  youRows: string[];
  /** An embroidery page's Trim over in mm (`specs/0160` criterion 111); `null` elsewhere. */
  trimOver: number | null;
  /** Plain lines under the machine line (`specs/0161` criterion 140); not checks. */
  notes: string[];
}

/** One tool of a CNC job in run order ("T1 Flat 3.175 mm · 2 operations"). */
export interface ToolOrderRow {
  id: string;
  number: number;
  name: string;
  /** The tool kind's key (`flat`, `ball`, `v_bit`, `drill`). */
  kind: string;
  text: string;
}

/** Group by tool, the Tool order and the stick-out line of a CNC job of several tools. */
export interface ToolOrder {
  group: boolean;
  rows: ToolOrderRow[];
  stickOut: string | null;
}

function asToolOrder(value: unknown): ToolOrder | null {
  if (!isObject(value) || typeof value.group !== "boolean" || !Array.isArray(value.rows)) return null;
  const rows: ToolOrderRow[] = [];
  for (const row of value.rows) {
    if (
      !isObject(row) ||
      typeof row.id !== "string" ||
      typeof row.number !== "number" ||
      typeof row.name !== "string" ||
      typeof row.kind !== "string" ||
      typeof row.text !== "string"
    ) {
      return null;
    }
    rows.push({ id: row.id, number: row.number, name: row.name, kind: row.kind, text: row.text });
  }
  return { group: value.group, rows, stickOut: typeof value.stick_out === "string" ? value.stick_out : null };
}

/** What the page says of the Frame button: whether it frames, and the cause if not. */
export interface FrameButton {
  enabled: boolean;
  cause: string | null;
}

/** The ring of a run in the Toolpath view: the row's digit, or `null` for the fixture glyph. */
export interface RingLabel {
  digit: number | null;
  x: number;
  y: number;
}

/** A CNC play bar's Material toggle: pressed, the map building, "Removed: 12.4 cm³". */
export interface MaterialToggle {
  on: boolean;
  building: boolean;
  removed: string | null;
}

/** A CNC map warning's marker in canvas CSS px (`specs/0161` criterion 110). */
export interface MaterialMarker {
  x: number;
  y: number;
  text: string;
  move: number;
}

/** The play bar (criterion 37). */
export interface PlayView {
  /** 0 to 1 of the job's time. */
  fraction: number;
  playing: boolean;
  readout: string;
  enabled: boolean;
  /** The fraction one arrow press moves (one stitch on an embroidery page); `null` elsewhere. */
  step: number | null;
  /** The thread at the head, "#RRGGBB" (embroidery); `null` elsewhere. */
  colour: string | null;
  /** The Speed segment pressed, 1, 4 or 16 (embroidery, `0160` E13); `null` elsewhere. */
  speed: number | null;
  /** The second line of a plotter with clamps (`0159` 20.3): the tools to load, the tool change
   * Play stands at, or empty; `null` elsewhere. */
  toolLine: string | null;
  /** A CNC page's Material toggle (`specs/0161` criteria 106, 109); `null` elsewhere. */
  material: MaterialToggle | null;
}

type Json = Record<string, unknown>;

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function asCount(value: unknown): number | null {
  return Number.isSafeInteger(value) && (value as number) >= 0 ? (value as number) : null;
}

/** A text or `null`; `undefined` for anything else. */
function asOptionalText(value: unknown): string | null | undefined {
  if (value === null) return null;
  return typeof value === "string" ? value : undefined;
}

/** Each item decoded by `decode`; `null` when one fails or `value` is no array. */
function asList<T>(value: unknown, decode: (item: unknown) => T | null): T[] | null {
  if (!Array.isArray(value)) return null;
  const out: T[] = [];
  for (const item of value) {
    const decoded = decode(item);
    if (decoded === null) return null;
    out.push(decoded);
  }
  return out;
}

function asStart(value: unknown): StartView | null {
  if (!isObject(value) || typeof value.damaged !== "boolean") return null;
  const current = value.value === null ? null : START_VALUES.find((word) => word === value.value);
  const options = asList(value.options, (item) => {
    if (!isObject(item) || typeof item.label !== "string") return null;
    const word = START_VALUES.find((candidate) => candidate === item.value);
    return word === undefined ? null : { value: word, label: item.label };
  });
  const point = asStartPoint(value.point);
  const anchor = asAnchor(value.anchor);
  if (current === undefined || options === null || point === undefined || anchor === undefined) return null;
  const origin = value.user_origin;
  const userOrigin =
    isObject(origin) && typeof origin.x === "number" && typeof origin.y === "number" ? { x: origin.x, y: origin.y } : null;
  return { value: current, damaged: value.damaged, options, userOrigin, point, anchor };
}

/** The point pick; `null` when it is absent (skipped by the host), `undefined` when it is malformed. */
function asStartPoint(value: unknown): StartPointView | null | undefined {
  if (value === undefined || value === null) return null;
  if (!isObject(value) || typeof value.missing !== "boolean") return undefined;
  const options = asList(value.options, (item) =>
    isObject(item) && typeof item.name === "string" && typeof item.note === "string"
      ? { name: item.name, note: item.note }
      : null,
  );
  if (options === null) return undefined;
  const selected = typeof value.selected === "number" ? value.selected : null;
  const notice = typeof value.notice === "string" ? value.notice : null;
  return { options, selected, missing: value.missing, notice };
}

/** The Anchor row; `null` when it is absent, `undefined` when it is malformed. */
function asAnchor(value: unknown): AnchorView | null | undefined {
  if (value === undefined || value === null) return null;
  if (!isObject(value)) return undefined;
  if (value.pressed === null) return { pressed: null };
  const pressed = ANCHOR_KEYS.find((key) => key === value.pressed);
  return pressed === undefined ? undefined : { pressed };
}

function asOption(value: unknown): FixtureOption | null {
  if (!isObject(value)) return null;
  const note = asOptionalText(value.note);
  if (typeof value.id !== "string" || typeof value.name !== "string" || typeof value.pickable !== "boolean" || note === undefined) {
    return null;
  }
  return { id: value.id, name: value.name, pickable: value.pickable, note };
}

/** The fixture pick of the Fixture jobs section: `null` for `null`, `undefined` for a broken value. */
export function asPick(value: unknown): FixturePick | null | undefined {
  if (value === null) return null;
  if (!isObject(value)) return undefined;
  const material = asOptionalText(value.material);
  const name = asOptionalText(value.name);
  const options = asList(value.options, asOption);
  if (material === undefined || name === undefined || options === null) return undefined;
  return { material, name, options };
}

export function asTarget(value: unknown): CheckTarget | null {
  if (!isObject(value)) return null;
  switch (value.kind) {
    case "none":
      return { kind: "none" };
    case "fixture_pick":
      return { kind: "fixture_pick" };
    case "start_pick":
      return { kind: "start_pick" };
    case "move":
      return Number.isInteger(value.index) && (value.index as number) >= 0
        ? { kind: "move", index: value.index as number }
        : null;
    case "items": {
      const ids = asList(value.ids, asId);
      const unfold = value.unfold === null ? null : asId(value.unfold);
      if (ids === null || (value.unfold !== null && unfold === null)) return null;
      return { kind: "items", ids, unfold };
    }
    case "operations": {
      const ids = asList(value.ids, asId);
      const focus = value.focus;
      if (ids === null || (focus !== null && focus !== "dither" && focus !== "lowest_power")) return null;
      return { kind: "operations", ids, focus };
    }
    default:
      return null;
  }
}

function asCheckAction(value: unknown): CheckAction | null | undefined {
  if (value === undefined) return null;
  if (!isObject(value)) return undefined;
  const label = value.label;
  if (label !== "Scale power" && label !== "Scale all" && label !== "Add Lettering") return undefined;
  const operations = asList(value.operations, asId);
  return operations === null ? undefined : { label, operations };
}

function asCheck(value: unknown): Check | null {
  if (!isObject(value)) return null;
  const count = asCount(value.count);
  const target = asTarget(value.target);
  const action = asCheckAction(value.action);
  if (
    (value.severity !== "block" && value.severity !== "warn") ||
    typeof value.text !== "string" ||
    typeof value.before !== "string" ||
    typeof value.button !== "string" ||
    typeof value.after !== "string" ||
    count === null ||
    target === null ||
    action === undefined
  ) {
    return null;
  }
  return {
    severity: value.severity,
    text: value.text,
    before: value.before,
    button: value.button,
    after: value.after,
    count,
    target,
    action,
  };
}

function asFixtureLine(value: unknown): FixtureLine | null | undefined {
  if (value === null) return null;
  if (!isObject(value) || typeof value.text !== "string" || typeof value.button !== "string" || typeof value.after !== "string") {
    return undefined;
  }
  const ids = asList(value.ids, asId);
  return ids === null ? undefined : { text: value.text, button: value.button, after: value.after, ids };
}

function asRunsLine(value: unknown): RunsLine | null | undefined {
  if (value === null) return null;
  if (
    !isObject(value) ||
    typeof value.text !== "string" ||
    typeof value.before !== "string" ||
    typeof value.button !== "string" ||
    typeof value.after !== "string"
  ) {
    return undefined;
  }
  return { text: value.text, before: value.before, button: value.button, after: value.after };
}

function asTotal(value: unknown): Total | null | undefined {
  if (value === null) return null;
  if (!isObject(value)) return undefined;
  const fixtures = asFixtureLine(value.fixtures);
  const runs = asRunsLine(value.runs);
  if ((typeof value.time !== "string" && value.time !== null) || runs === undefined || fixtures === undefined || typeof value.lengths !== "string") {
    return undefined;
  }
  return { time: value.time as string | null, runs, fixtures, lengths: value.lengths };
}

function asExport(value: unknown): ExportButton | null {
  if (!isObject(value)) return null;
  const tooltip = asOptionalText(value.tooltip);
  if (
    typeof value.enabled !== "boolean" ||
    tooltip === undefined ||
    typeof value.file_type !== "string" ||
    typeof value.extension !== "string"
  ) {
    return null;
  }
  return { enabled: value.enabled, tooltip, fileType: value.file_type, extension: value.extension };
}

function asSend(value: unknown): SendButton | null | undefined {
  if (value === undefined || value === null) return null;
  if (!isObject(value)) return undefined;
  const text = value.text === undefined ? null : asOptionalText(value.text);
  const cause = value.cause === undefined ? null : SEND_CAUSES.find((word) => word === value.cause);
  if (
    typeof value.enabled !== "boolean" ||
    text === undefined ||
    cause === undefined ||
    typeof value.profile_id !== "string" ||
    typeof value.address !== "string"
  ) {
    return undefined;
  }
  const starts = value.starts === undefined ? false : value.starts;
  const job = value.job === undefined ? 0 : value.job;
  if (typeof starts !== "boolean" || typeof job !== "number") return undefined;
  const family = typeof value.family === "string" ? value.family : "";
  return { enabled: value.enabled, cause, text, profileId: value.profile_id, address: value.address, family, starts, job };
}

/** The Frame button of a group; `null` for a broken value. */
function asFrame(value: unknown): FrameButton | null {
  if (!isObject(value) || typeof value.enabled !== "boolean") return null;
  if (value.cause !== null && typeof value.cause !== "string") return null;
  return { enabled: value.enabled, cause: value.cause };
}

/** The output group from its JSON value; `null` for `null` (another page) or a broken value. */
export function decodeOutputGroup(value: unknown): OutputGroup | null {
  if (!isObject(value)) return null;
  // A family page has no Start pick and no Frame button: the keys are absent (ADR 0098).
  const start = value.start === undefined ? undefined : asStart(value.start);
  const checks = asList(value.checks, asCheck);
  const total = asTotal(value.total);
  const exportButton = asExport(value.export);
  const send = asSend(value.send);
  const frame = value.frame === undefined ? undefined : asFrame(value.frame);
  // Only a laser or CNC page has the Reference marks row: the key is absent elsewhere.
  const referenceMarks = value.referenceMarks === undefined ? null : asReferenceMarks(value.referenceMarks);
  const pagePoints = value.pagePoints === undefined ? null : asPagePoints(value.pagePoints);
  const controls = value.controls === "full" || value.controls === "cnc" || value.controls === "job" ? value.controls : null;
  if (
    controls === null ||
    typeof value.machine !== "string" ||
    typeof value.toolpath_view !== "boolean" ||
    start === null ||
    checks === null ||
    total === undefined ||
    exportButton === null ||
    send === undefined ||
    frame === null ||
    (value.referenceMarks !== undefined && referenceMarks === null) ||
    (value.pagePoints !== undefined && pagePoints === null)
  ) {
    return null;
  }
  return {
    machine: value.machine,
    start: start ?? null,
    referenceMarks,
    pagePoints,
    checks,
    total,
    export: exportButton,
    send,
    toolpathView: value.toolpath_view,
    frame: frame ?? null,
    controls,
    fabric: typeof value.fabric === "string" ? value.fabric : null,
    tools: asToolOrder(value.tools),
    raiseOver: typeof value.raiseOver === "boolean" ? value.raiseOver : null,
    youRows: Array.isArray(value.youRows) ? value.youRows.filter((r): r is string => typeof r === "string") : [],
    trimOver: typeof value.trim_over === "number" ? value.trim_over : null,
    notes: Array.isArray(value.notes) ? value.notes.filter((n): n is string => typeof n === "string") : [],
  };
}

/** One row of the page's points list: millimetres of the job file's coordinates. */
export interface PagePointRow {
  name: string;
  x: number;
  y: number;
  shown: boolean;
}

/** The Page points block (`specs/0140-laser-positioning` LP12, LP16). */
export interface PagePointsView {
  points: PagePointRow[];
  /** 100 points: Add point greys. */
  full: boolean;
  /** The fixed first row once a user origin is stored, in mm. */
  userOrigin: [number, number] | null;
}

/** The Page points block; `null` when the page has none or the value is broken. */
function asPagePoints(value: unknown): PagePointsView | null {
  if (!isObject(value) || typeof value.full !== "boolean") return null;
  const points = asList(value.points, (item) =>
    isObject(item) &&
    typeof item.name === "string" &&
    Number.isFinite(item.x) &&
    Number.isFinite(item.y) &&
    typeof item.shown === "boolean"
      ? { name: item.name, x: item.x as number, y: item.y as number, shown: item.shown }
      : null,
  );
  if (points === null) return null;
  const origin = numbers(value.userOrigin, 2);
  return { points, full: value.full, userOrigin: origin === null ? null : [origin[0], origin[1]] };
}

/** The Reference marks row; `null` when the page has none. */
function asReferenceMarks(value: unknown): ReferenceMarksRow | null {
  if (!isObject(value) || typeof value.on !== "boolean") return null;
  return { on: value.on, reason: typeof value.reason === "string" ? value.reason : null };
}

/** The job's two reference crosses in canvas CSS px (`reference_marks_canvas_json`). */
export interface MarksOnCanvas {
  /** Burned by a Cut: the red line, else ink. */
  cut: boolean;
  /** Half the length of one arm, at least 6. */
  half: number;
  marks: [[number, number], [number, number]];
  /** A mill's spot is a disc of this radius in px (at least 4); a laser's mark is a cross and has none. */
  disc: number | null;
}

/** The canvas marks from their JSON text; `null` when none is drawn or the text is broken. */
export function decodeMarksOnCanvas(text: string): MarksOnCanvas | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isObject(value) || typeof value.cut !== "boolean" || typeof value.half !== "number" || !Array.isArray(value.marks) || value.marks.length !== 2) return null;
  const at = (v: unknown): [number, number] | null =>
    Array.isArray(v) && v.length === 2 && Number.isFinite(v[0]) && Number.isFinite(v[1]) ? [v[0] as number, v[1] as number] : null;
  const [a, b] = [at(value.marks[0]), at(value.marks[1])];
  const disc = typeof value.disc === "number" && Number.isFinite(value.disc) ? value.disc : null;
  return a === null || b === null || !Number.isFinite(value.half) ? null : { cut: value.cut, half: value.half, marks: [a, b], disc };
}

/** The ring labels of the Toolpath view; `null` for a broken value. */
export function decodeRingLabels(value: unknown): RingLabel[] | null {
  return asList(value, (item) => {
    if (!isObject(item) || !Number.isFinite(item.x) || !Number.isFinite(item.y)) return null;
    const digit = item.digit === null ? null : asCount(item.digit);
    if (digit === undefined || (item.digit !== null && digit === null)) return null;
    return { digit, x: item.x as number, y: item.y as number };
  });
}

/** The play bar from its JSON value; `null` while the Toolpath view is not pressed or broken. */
export function decodePlayView(value: unknown): PlayView | null {
  if (!isObject(value)) return null;
  const { fraction } = value;
  if (
    typeof fraction !== "number" ||
    !(fraction >= 0 && fraction <= 1) ||
    typeof value.playing !== "boolean" ||
    typeof value.readout !== "string" ||
    typeof value.enabled !== "boolean"
  ) {
    return null;
  }
  const step = typeof value.step === "number" && value.step > 0 ? value.step : null;
  const colour = typeof value.colour === "string" ? value.colour : null;
  const speed = typeof value.speed === "number" ? value.speed : null;
  const toolLine = typeof value.toolLine === "string" ? value.toolLine : null;
  const m = value.material;
  const material =
    isObject(m) && typeof m.on === "boolean" && typeof m.building === "boolean"
      ? {
          on: m.on,
          building: m.building,
          removed: typeof m.removed === "string" ? m.removed : null,
        }
      : null;
  return { fraction, playing: value.playing, readout: value.readout, enabled: value.enabled, step, colour, speed, toolLine, material };
}

/** [`decodeOutputGroup`] of a JSON text. */
export function decodeOutputGroupText(text: string): OutputGroup | null {
  try {
    return decodeOutputGroup(JSON.parse(text));
  } catch {
    return null;
  }
}

/** The map warnings' markers of a JSON text; none for a broken one. */
export function decodeMaterialMarkersText(text: string): MaterialMarker[] {
  try {
    return (
      asList(JSON.parse(text), (item) =>
        isObject(item) &&
        Number.isFinite(item.x) &&
        Number.isFinite(item.y) &&
        typeof item.text === "string" &&
        Number.isInteger(item.move)
          ? { x: item.x as number, y: item.y as number, text: item.text, move: item.move as number }
          : null,
      ) ?? []
    );
  } catch {
    return [];
  }
}

/** [`decodeRingLabels`] of a JSON text. */
export function decodeRingLabelsText(text: string): RingLabel[] {
  try {
    return decodeRingLabels(JSON.parse(text)) ?? [];
  } catch {
    return [];
  }
}

/** [`decodePlayView`] of a JSON text. */
export function decodePlayViewText(text: string): PlayView | null {
  try {
    return decodePlayView(JSON.parse(text));
  } catch {
    return null;
  }
}

/** The user origin's marks in canvas CSS px (`specs/0118` W46, W47): the cross and the dashed
 * burn box `[x, y, width, height]`, each `null` while not shown. */
export interface UserOriginMarks {
  cross: [number, number] | null;
  box: [number, number, number, number] | null;
}

const NO_MARKS: UserOriginMarks = { cross: null, box: null };

function numbers(value: unknown, length: number): number[] | null {
  return Array.isArray(value) && value.length === length && value.every((n) => typeof n === "number") ? value : null;
}

/** `user_origin_marks_json()` decoded; unreadable text is no marks. */
export function decodeUserOriginMarks(text: string): UserOriginMarks {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return NO_MARKS;
  }
  if (!isObject(value)) return NO_MARKS;
  const cross = numbers(value.cross, 2);
  const box = numbers(value.box, 4);
  return {
    cross: cross === null ? null : [cross[0], cross[1]],
    box: box === null ? null : [box[0], box[1], box[2], box[3]],
  };
}

/** One cross of a point whose eye is on, in canvas CSS px (`page_point_marks_json`). */
export interface PointMark {
  at: [number, number];
  name: string;
}

/** `page_point_marks_json()` decoded; unreadable text is no marks. */
export function decodePointMarks(text: string): PointMark[] {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return [];
  }
  return (
    asList(value, (item) => {
      const at = isObject(item) ? numbers(item.at, 2) : null;
      return isObject(item) && at !== null && typeof item.name === "string" ? { at: [at[0], at[1]], name: item.name } : null;
    }) ?? []
  );
}

/** "Point 4 stored" for the screen reader (`specs/0140-laser-positioning` LP13). */
export function pointStoredWords(name: string): string {
  return `${name} stored`;
}

/** The screen reader's words for a stored point (`specs/0118` W41). */
export function userOriginWords(x: number, y: number): string {
  return `User origin X ${x.toFixed(2)} mm, Y ${y.toFixed(2)} mm`;
}
