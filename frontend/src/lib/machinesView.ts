/**
 * The decoders of the Machines tab (`curvyo-editor-wasm/src/session/machines/`, ADR 0098
 * decisions 4 and 5) and of the Machine group of an output page's Document tab. A broken value
 * decodes to `null` and the tab shows nothing rather than a guess.
 */

/** One field of a machine's body, in the order of UX unify 4.3. */
export interface MachineField {
  key: string;
  label: string;
  value: string;
  unit: string;
  kind: "number" | "switch" | "corner" | "text" | "entry" | "strip" | "pick";
  /** Greyed in place with this cause, its value kept (the pulse while Laser mode is off). */
  greyed?: string;
  /** The corners an Origin field offers when not all four (a plotter's two); a strip's cells. */
  choices?: string[];
  /** A pick's rows: the value, its name and the muted detail (`0160` UX 24.1: "PES", "Brother"). */
  rows?: {
    id: string;
    name: string;
    detail: string;
    status?: string;
    /** The whole second line: every conflict of the dialect as its full sentence (`specs/bkdk` ux-notes 9.2). */
    statusFull?: string;
    /** What this dialect cannot write of the machine; the chosen row's sentences go under the pick. */
    conflicts?: string[];
    selected?: boolean;
  }[];
  /** `read` for a value taken from the machine, `entered` after a hand edit over a taken value (LQ14 A). */
  state?: "read" | "entered";
  /** Why the field is read-only while the connector holds the row (`specs/bkdk` ux-notes 2.1). */
  locked?: string;
}

/** One value of the Motion group; `state` is read, entered, default or max_feed (empty on a built-in). */
export interface MotionValue {
  key: string;
  value: string;
  state: "read" | "entered" | "default" | "max_feed" | "";
}

/** The Motion group of a laser (`specs/0174` UX 1). */
export interface MachineMotion {
  rapid: [MotionValue, MotionValue];
  acceleration: [MotionValue, MotionValue];
}

/** A laser machine's Connection group: a plain library write without a step. */
export interface MachineConnection {
  connector_address: string;
  controller_port: string;
  baud_rate: number;
  /** The id of the profile's machine on that connector, `null` for none (`specs/0177` MM13). */
  machine_id: string | null;
}

/** One named work area of a plotter or embroidery machine (lead decision 2026-11-28). */
export interface MachineWorkArea {
  name: string;
  width: string;
  height: string;
}

/** One head of a laser machine (`specs/qg91-machine-heads`): the numbers as the fields show
 * them, empty for none. */
export interface MachineHead {
  id: string;
  name: string;
  /** The optical power in W. */
  power: string;
  /** The head's own max feed in mm/min; empty is the machine's. */
  max_feed: string;
  /** The spot size in mm (`specs/qg91-machine-heads` criterion 26); empty or absent is none. */
  spot?: string;
}

/** The Heads section of a maker's laser. */
export interface MachineHeads {
  /** The machine's max feed, what an empty head feed stands for. */
  machine_feed: string;
  rows: MachineHead[];
  /** What a power test stored on the machine, read-only; absent when nothing is stored. */
  results?: string;
}

/** The Air pump of a laser machine (`specs/qg91-machine-heads` criterion 35): the numbers as the
 * fields show them. */
export interface MachineAirPump {
  /** `controller` or `hook`. */
  drive: "controller" | "hook";
  default_flow: string;
  output: string;
  /** The connector add-on id, empty for none. */
  hook: string;
}

/** One machine row. */
export interface MachineRow {
  id: string;
  name: string;
  line2: string;
  builtin: boolean;
  /** The machine the active page uses (the page-use marker). */
  used: boolean;
  fields: MachineField[];
  /** A maker's laser's connection; `null` elsewhere. */
  connection: MachineConnection | null;
  /** A plotter's or embroidery machine's work areas; `null` for a laser or CNC. */
  workAreas: MachineWorkArea[] | null;
  /** A Design Space plotter's Tools field (`0159` criterion 45): switches, or plain lines on a
   * built-in; `null` elsewhere. */
  tools: MachineField[] | null;
  /** A laser's Motion group; absent elsewhere. */
  motion?: MachineMotion;
  /** A maker's laser's Heads section; absent on a built-in and elsewhere. */
  heads?: MachineHeads;
  /** A maker's laser's Add-ons section: its Air pump or `null`; absent on a built-in and
   * elsewhere (`specs/qg91-machine-heads` criterion 34). */
  addons?: { air_pump: MachineAirPump | null };
}

/** One family's section. */
export interface MachineSection {
  /** The family key as the session sends it (`plotter`, `embroidery`, `cnc` and the laser's). */
  family: string;
  /** The process a row's Add page adds its page with (the family's process id from the session). */
  process: string;
  word: string;
  /** The family's maker machines keep maintenance tasks on their connector (`zxzg`). */
  maintenance: boolean;
  rows: MachineRow[];
  active: boolean;
  notices: string[];
}

/** One kind's predefined machines in Add machine's pick (`specs/0171` criterion 1). */
export interface PredefinedGroup {
  family: string;
  word: string;
  process: string;
  rows: { id: string; name: string; detail: string }[];
}

/** The pick's groups from the session's JSON; none when the text is not that. */
export function decodePredefined(text: string): PredefinedGroup[] {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return [];
  }
  if (!Array.isArray(value)) return [];
  return value.filter(
    (g): g is PredefinedGroup =>
      isObject(g) && typeof g.family === "string" && typeof g.word === "string" && typeof g.process === "string" && Array.isArray(g.rows),
  );
}

/** The inline question after an edit (Frage 434 C). */
export interface MachineFollow {
  id: string;
  sentence: string;
  pages: number;
}

/** The whole Machines tab. */
export interface MachinesView {
  sections: MachineSection[];
  follow: MachineFollow | null;
}

/** The Machine group of an output page: the picker and the copy's state. */
export interface MachinePicker {
  family: MachineSection["family"];
  id: string | null;
  /** The connector address of the machine's record, empty for a built-in or none. */
  address?: string;
  name: string;
  state: "differs" | "missing" | null;
  profiles: { id: string; name: string; detail: string; chosen: boolean }[];
  /** The page's work-area pick on a plotter or embroidery page; `null` on a laser or CNC page. */
  workAreas: { index: number; name: string; detail: string; chosen: boolean }[] | null;
  /** The picker's label name: the chosen area's, or the stored name (or "W × H mm") while missing. */
  workAreaName: string | null;
  /** "Work area no longer in the machine" while the page's stored work area is not in the list. */
  workAreaNotice: string | null;
  /** The Fabric pick of an embroidery page (`specs/0160` criterion 97); absent or `null` elsewhere. */
  fabric?: FabricPick | null;
  /** The Material pick of a CNC page (`specs/0161` criterion 64); absent or `null` elsewhere. */
  cncMaterial?: { value: string; names: string[] } | null;
  /** The Head pick of a laser page whose machine copy has heads (`specs/qg91-machine-heads`
   * criterion 3); absent or `null` otherwise. */
  heads?: HeadPick | null;
  /** The CNC materials of that pick, each with its id (`specs/hhhm-cnc-materials` criterion 4). */
  cncMaterials?: {
    valueKey: string;
    options: { name: string; materialId: string; key: string }[];
    missing: { id: string; name: string } | null;
  } | null;
  /** The page's Safe range while its Material is a CNC material (`specs/hhhm-cnc-materials` criterion 12). */
  cncSafeRange?: { value: number; line: string; window: string | null } | null;
}

/** The Head pick of a page: the active head's name and every head with what it sets. */
export interface HeadPick {
  name: string;
  rows: { id: string; name: string; detail: string; chosen: boolean }[];
}

/** An embroidery page's Fabric pick: the page's fabric (`null`: No fabric) and the pickable ones. */
export interface FabricPick {
  chosen: { id: string; name: string; missing: boolean; line: string } | null;
  options: { id: string; name: string }[];
}

type Json = Record<string, unknown>;

function isObject(value: unknown): value is Json {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

const KINDS = ["number", "switch", "corner", "text", "entry", "strip", "pick"] as const;

function asField(value: unknown): MachineField | null {
  if (!isObject(value)) return null;
  const { key, label, unit, kind } = value;
  if (typeof key !== "string" || typeof label !== "string" || typeof unit !== "string") return null;
  if (typeof value.value !== "string" || !(KINDS as readonly unknown[]).includes(kind)) return null;
  const field: MachineField = { key, label, value: value.value, unit, kind: kind as MachineField["kind"] };
  if (typeof value.greyed === "string") field.greyed = value.greyed;
  if (Array.isArray(value.choices)) field.choices = value.choices.filter((c): c is string => typeof c === "string");
  if (Array.isArray(value.rows)) {
    field.rows = value.rows
      .filter(
        (r): r is { id: string; name: string; detail: string; status?: unknown; status_full?: unknown; conflicts?: unknown; selected?: unknown } =>
          isObject(r) && typeof r.id === "string" && typeof r.name === "string" && typeof r.detail === "string",
      )
      .map((r) => ({
        id: r.id,
        name: r.name,
        detail: r.detail,
        ...(typeof r.status === "string" ? { status: r.status } : {}),
        ...(typeof r.status_full === "string" ? { statusFull: r.status_full } : {}),
        ...(Array.isArray(r.conflicts) ? { conflicts: r.conflicts.filter((c): c is string => typeof c === "string") } : {}),
        ...(r.selected === true ? { selected: true } : {}),
      }));
  }
  return field;
}

function asConnection(value: unknown): MachineConnection | null {
  if (!isObject(value)) return null;
  const { connector_address, controller_port, baud_rate, machine_id } = value;
  if (typeof connector_address !== "string" || typeof controller_port !== "string" || typeof baud_rate !== "number") {
    return null;
  }
  return { connector_address, controller_port, baud_rate, machine_id: typeof machine_id === "string" ? machine_id : null };
}

function asWorkAreas(value: unknown): MachineWorkArea[] | null {
  if (!Array.isArray(value)) return null;
  const areas = value.filter(
    (a): a is MachineWorkArea =>
      isObject(a) && typeof a.name === "string" && typeof a.width === "string" && typeof a.height === "string",
  );
  return areas.length === value.length ? areas.map(({ name, width, height }) => ({ name, width, height })) : null;
}

function asTools(value: unknown): MachineField[] | null {
  if (!Array.isArray(value)) return null;
  const fields = value.map(asField);
  return fields.some((f) => f === null) ? null : (fields as MachineField[]);
}

function asHeads(value: unknown): MachineHeads | undefined {
  if (!isObject(value) || typeof value.machine_feed !== "string" || !Array.isArray(value.rows)) return undefined;
  const rows = value.rows.filter(
    (h): h is MachineHead =>
      isObject(h) &&
      typeof h.id === "string" &&
      typeof h.name === "string" &&
      typeof h.power === "string" &&
      typeof h.max_feed === "string" &&
      (h.spot === undefined || typeof h.spot === "string"),
  );
  if (rows.length !== value.rows.length) return undefined;
  if (value.results !== undefined && typeof value.results !== "string") return undefined;
  return {
    ...(typeof value.results === "string" ? { results: value.results } : {}),
    machine_feed: value.machine_feed,
    rows: rows.map(({ id, name, power, max_feed, spot }) => ({ id, name, power, max_feed, spot: spot ?? "" })),
  };
}

function asAddons(value: unknown): { air_pump: MachineAirPump | null } | undefined {
  if (!isObject(value)) return undefined;
  const pump = value.air_pump;
  if (pump === null) return { air_pump: null };
  if (
    !isObject(pump) ||
    (pump.drive !== "controller" && pump.drive !== "hook") ||
    typeof pump.default_flow !== "string" ||
    typeof pump.output !== "string" ||
    typeof pump.hook !== "string"
  ) {
    return undefined;
  }
  return { air_pump: { drive: pump.drive, default_flow: pump.default_flow, output: pump.output, hook: pump.hook } };
}

function asRow(value: unknown): MachineRow | null {
  if (!isObject(value) || !Array.isArray(value.fields)) return null;
  const { id, name, line2, builtin } = value;
  if (typeof id !== "string" || typeof name !== "string" || typeof line2 !== "string" || typeof builtin !== "boolean") {
    return null;
  }
  const fields = value.fields.map(asField);
  if (fields.some((f) => f === null)) return null;
  return {
    id,
    name,
    line2,
    builtin,
    used: value.used === true,
    fields: fields as MachineField[],
    connection: asConnection(value.connection),
    workAreas: asWorkAreas(value.work_areas),
    tools: asTools(value.tools),
    ...(asHeads(value.heads) ? { heads: asHeads(value.heads) } : {}),
    ...(asAddons(value.addons) ? { addons: asAddons(value.addons) } : {}),
  };
}

/** The Machines tab from its JSON text; `null` for a broken value. */
export function decodeMachinesView(text: string): MachinesView | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (!isObject(value) || !Array.isArray(value.sections)) return null;
  const sections: MachineSection[] = [];
  for (const raw of value.sections) {
    if (!isObject(raw) || typeof raw.family !== "string" || typeof raw.process !== "string" || !Array.isArray(raw.rows)) return null;
    const rows = raw.rows.map(asRow);
    if (rows.some((r) => r === null) || typeof raw.word !== "string" || typeof raw.active !== "boolean") return null;
    const notices = Array.isArray(raw.notices) ? raw.notices.filter((n): n is string => typeof n === "string") : [];
    sections.push({ family: raw.family, process: raw.process, word: raw.word, maintenance: raw.maintenance === true, rows: rows as MachineRow[], active: raw.active, notices });
  }
  const f = value.follow;
  const follow =
    isObject(f) && typeof f.id === "string" && typeof f.sentence === "string" && typeof f.pages === "number"
      ? { id: f.id, sentence: f.sentence, pages: f.pages }
      : null;
  return { sections, follow };
}
