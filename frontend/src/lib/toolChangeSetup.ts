// The Set up steps of the tool change (`specs/3q0n-machine-setup-and-jog` slice 7, S7-C24, S7-C25,
// `ux-notes.md` 11.10): the typed answers as a draft, which steps a scenario has, the summaries
// and the draft as the session takes it. Pure, so it is tested without a window; every rule that
// decides is the session's (`machine_change_resolve_json`, `machine_change_store`).

export type ChangeScenario = "manual" | "plate" | "sensor" | "plate_on_stock" | "changer";
export type ChangeStepId = "tool" | "position" | "target" | "changer" | "magazine";

/** A pair of numbers typed one by one: a half pair is not sent. */
export type Pair = [number | undefined, number | undefined];

/** One magazine pocket as typed: whole only when all three are there (slice 9, UX 13.9). */
export interface PocketDraft {
  tool?: number;
  at?: Pair;
  pick_z?: number;
}

/** What the maker answered in steps 6 to 8; machine mm unless noted. */
export interface ChangeDraft {
  scenario?: ChangeScenario;
  feed?: number;
  max?: number;
  safe_z?: number;
  where?: "stops" | "position";
  change_at?: Pair;
  /** The plate's (B) or the sensor's (C) machine position. */
  at?: Pair;
  top?: number;
  thickness?: number;
  stock_where?: "centre" | "position";
  /** Scenario D's touch point in work mm. */
  stock_at?: Pair;
  /** The changer (slice 9): who runs the change, the drawbar word and its dwell, the pockets. */
  path?: "written" | "controller_macro";
  drawbar?: "M7" | "M8";
  dwell?: number;
  pockets?: PocketDraft[];
  /** The route's waypoints as stored: these steps never edit them (1n95 slice F). */
  route?: [number, number][];
}

/** The scenario list of step 6 (UX 11.10, 13.9). */
export const SCENARIOS: { value: ChangeScenario; label: string; note: string }[] = [
  { value: "manual", label: "Manual", note: "no measuring" },
  { value: "plate", label: "Touch plate", note: "at a position" },
  { value: "sensor", label: "Tool length sensor", note: "fixed on the bed" },
  { value: "plate_on_stock", label: "Plate on the workpiece", note: "top of the stock" },
  { value: "changer", label: "Tool changer", note: "ATC" },
];

/** The steps a mill has after Test runs: Manual stops at the change position. */
export function changeSteps(scenario: ChangeScenario | undefined): ChangeStepId[] {
  if (scenario === "changer") return ["tool", "changer", "magazine", "target"];
  return scenario === "manual" ? ["tool", "position"] : ["tool", "position", "target"];
}

export function changeTitle(step: ChangeStepId, scenario: ChangeScenario | undefined): string {
  if (step === "tool") return "Tool change";
  if (step === "position") return "Change position";
  if (step === "changer") return "Tool changer";
  if (step === "magazine") return "Magazine";
  if (scenario === "sensor" || scenario === "changer") return "Sensor position";
  return scenario === "plate_on_stock" ? "Plate on the workpiece" : "Plate position";
}

/** The number a typed text is, `null` when it is not one: commas and the minus sign of the
 * readout ("−2.000") read as typed. */
export function parseMm(text: string): number | null {
  const clean = text.replace(/,/g, "").replace(/−/g, "-").trim();
  if (clean === "" || !/^-?\d*\.?\d+$/.test(clean)) return null;
  return Number(clean);
}

/** A number as a field shows it: three decimals. */
export function mmText(value: number | undefined): string {
  return value === undefined ? "" : value.toFixed(3);
}

const NO_SEND = undefined;

function whole(pair: Pair | undefined): [number, number] | null {
  return pair !== undefined && pair[0] !== undefined && pair[1] !== undefined ? [pair[0], pair[1]] : null;
}

/** The draft as the session takes it (`Draft` of `machine_pane/change_setup.rs`); `half` is a
 * pair that is checked with its other number at 0, so the first typed axis can be refused. */
export function sessionDraft(d: ChangeDraft, half = false): Record<string, unknown> {
  const pair = (p: Pair | undefined) => {
    if (p === undefined) return NO_SEND;
    if (half && (p[0] !== undefined || p[1] !== undefined)) return [p[0] ?? 0, p[1] ?? 0];
    return whole(p) ?? NO_SEND;
  };
  const changer = d.scenario === "changer";
  return {
    scenario: d.scenario,
    safe_z: d.safe_z,
    change_at: d.where === "position" && !changer ? pair(d.change_at) : null,
    at: pair(d.at),
    top: d.top,
    thickness: d.thickness,
    stock_at: d.stock_where === "position" ? pair(d.stock_at) : null,
    feed: d.feed,
    max: d.max,
    ...(changer
      ? {
          path: d.path,
          drawbar: d.drawbar,
          dwell: d.dwell,
          pockets: (d.pockets ?? []).flatMap((p) => (wholePocket(p) ? [{ tool: p.tool, at: p.at, pick_z: p.pick_z }] : [])),
          route: d.route,
        }
      : {}),
  };
}

/** A pocket with every number typed. */
export function wholePocket(p: PocketDraft): p is { tool: number; at: [number, number]; pick_z: number } {
  return p.tool !== undefined && whole(p.at) !== null && p.pick_z !== undefined;
}

/** Whether the step has everything it asks (Next is greyed until then, UX 11.10). */
export function changeAnswered(step: ChangeStepId, d: ChangeDraft): boolean {
  if (step === "tool") return d.scenario !== undefined;
  if (step === "changer") {
    const written = d.path === "written" && d.drawbar !== undefined && d.dwell !== undefined;
    return d.safe_z !== undefined && (written || d.path === "controller_macro");
  }
  if (step === "magazine") return (d.pockets ?? []).length > 0 && (d.pockets ?? []).every(wholePocket);
  if (step === "position") {
    return d.safe_z !== undefined && (d.where !== "position" || whole(d.change_at) !== null);
  }
  if (d.scenario === "plate") return whole(d.at) !== null && d.thickness !== undefined;
  if (d.scenario === "sensor" || d.scenario === "changer") return whole(d.at) !== null && d.top !== undefined;
  if (d.scenario === "plate_on_stock") {
    return d.thickness !== undefined && (d.stock_where !== "position" || whole(d.stock_at) !== null);
  }
  return true;
}

/** The draft a stored description reads as. */
export function draftOfStored(stored: Record<string, unknown> | null): ChangeDraft {
  if (stored === null) return {};
  const num = (v: unknown) => (typeof v === "number" ? v : undefined);
  const pair = (v: unknown): Pair | undefined =>
    Array.isArray(v) && v.length === 2 ? [num(v[0]), num(v[1])] : undefined;
  const scenario = stored.scenario as ChangeScenario;
  const pockets = Array.isArray(stored.pockets)
    ? (stored.pockets as Record<string, unknown>[]).map((p) => ({ tool: num(p.tool), at: pair(p.at), pick_z: num(p.pick_z) }))
    : undefined;
  const route = Array.isArray(stored.route) ? (stored.route as [number, number][]) : undefined;
  const change_at = pair(stored.change_at);
  const stock_at = pair(stored.stock_at);
  return {
    scenario,
    feed: num(stored.feed),
    max: num(stored.max),
    safe_z: num(stored.safe_z),
    where: change_at === undefined ? "stops" : "position",
    change_at,
    at: pair(stored.at),
    top: num(stored.top),
    thickness: num(stored.thickness),
    stock_where: stock_at === undefined ? "centre" : "position",
    stock_at,
    ...(scenario === "changer"
      ? { path: stored.path as ChangeDraft["path"], drawbar: stored.drawbar as ChangeDraft["drawbar"], dwell: num(stored.dwell), pockets, route }
      : {}),
  };
}

const xy = (p: Pair | undefined) => (p === undefined ? "" : `X ${mmText(p[0])} Y ${mmText(p[1])}`);

/** The one line a done step shows (UX 11.10); `skipped` reads "As today". */
export function changeSummary(step: ChangeStepId, d: ChangeDraft, skipped: boolean): string {
  if (skipped) return "As today";
  const label = SCENARIOS.find((s) => s.value === d.scenario)?.label ?? "Manual";
  if (step === "tool") {
    if (d.scenario === undefined || d.scenario === "manual") return label;
    return `${label} · ${d.feed ?? 50} mm/min, at most ${d.max ?? "?"} mm`;
  }
  if (step === "changer") {
    const words = d.path === "controller_macro" ? "The controller's macro" : `Curvyo writes the moves · drawbar ${d.drawbar ?? "M8"}, ${d.dwell ?? 0} s`;
    return `${words} · safe Z ${mmText(d.safe_z).replace("-", "−")}`;
  }
  if (step === "magazine") {
    const n = (d.pockets ?? []).length;
    return `${n} ${n === 1 ? "pocket" : "pockets"}`;
  }
  if (step === "position") {
    const z = `Safe Z ${mmText(d.safe_z).replace("-", "−")}`;
    return d.where === "position" ? `${z} · ${xy(d.change_at)}` : `${z} · where it stops`;
  }
  if (d.scenario === "sensor" || d.scenario === "changer") return `${xy(d.at)} · top ${mmText(d.top)}`;
  if (d.scenario === "plate") return `${xy(d.at)} · plate ${mmText(d.thickness)} mm`;
  return d.stock_where === "position"
    ? `Plate ${mmText(d.thickness)} mm · ${xy(d.stock_at)}`
    : `Plate ${mmText(d.thickness)} mm · at the stock's centre`;
}

/** Why "Set from here" is greyed (the 7.10 causes), `null` when the head's position may be
 * taken: only while the machine is Idle and reported a machine position. */
export function setHereCause(
  browser: boolean,
  linkCause: string | null,
  state: string | null,
  position: [number, number, number] | null | undefined,
): string | null {
  if (browser) return "Not available in the browser";
  if (linkCause !== null) return linkCause;
  if (state !== "Idle") return state === null ? "Not connected" : `The machine is ${state}`;
  return position === null || position === undefined ? "No position reported" : null;
}
