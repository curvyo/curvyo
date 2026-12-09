/**
 * The decoder of the colour block's view (`colour_blocks_json`, `specs/0022-color-management`):
 * the old and current colour of Stroke and Fill, the colour history and the palettes, every field
 * checked at runtime; a wrong shape decodes to `null` (the extras are not drawn) rather than a
 * guess. Every text is formatted in Rust.
 */

export type ColourSide = "stroke" | "fill";

/** The old and current colour of one paint. `null` colours are mixed. */
export interface SideView {
  /** `#RRGGBBAA`, `null` while the old colours differ. */
  old: string | null;
  oldMixed: boolean;
  /** Old differs from the current colour of at least one object: the restore button acts. */
  differs: boolean;
  /** `#RRGGBBAA`, `null` while the current colours differ. */
  current: string | null;
  currentMixed: boolean;
  /** Why "Add current color" is inert, `""` when it acts. */
  addCause: string;
  /** The thread every selected paint carries (R9, UX notes U30), `null` for none or when they differ. */
  thread: ThreadView | null;
  /** Some selected paints carry a thread and the threads differ or some paints have none. */
  threadsDiffer: boolean;
  /** The thread of the old colour, `null` for none. */
  oldThread: ThreadView | null;
}

/** The thread link of a paint as the colour view reports it. */
export interface ThreadView {
  maker: string;
  code: string;
  name: string | null;
  /** The RGB the link was applied with, `#RRGGBB`. */
  rgb: string;
}

export interface PaletteEntryView {
  hex: string;
  /** The name of a built-in entry. */
  name: string | null;
  /** The thread maker and code of an entry that carries a link (R9). */
  maker: string | null;
  code: string | null;
}

/** Where a palette comes from: the maker's library, the project's copy of one this computer lacks
 * (R7), or an extension (R8). The last two are read-only. */
export type PaletteOrigin = "library" | "project" | "provided";

export interface PaletteView {
  id: string;
  name: string;
  origin: PaletteOrigin;
  /** Why an edit is inert: "In this project" or "Provided by <extension>"; `""` for the library. */
  cause: string;
  /** The caption of the group the chooser lists it under (UX notes U30). */
  group: string;
  entries: PaletteEntryView[];
}

export interface ColourBlocksView {
  stroke: SideView;
  fill: SideView;
  /** `#RRGGBBAA`, newest first: the colours used in all projects. */
  history: string[];
  /** The colours used in this project, newest first (it travels with the file). */
  projectHistory: string[];
  palettes: PaletteView[];
  /** The active palette's id, `null` when none is active. */
  active: string | null;
  unreadable: number;
  atCap: boolean;
  /** The paint the eyedropper is picking for (`palette` for Pick color into palette), or empty. */
  pickTarget: string;
  /** Why Pick color into palette is inert, `""` when it acts. */
  pickCause: string;
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

const isHexOrNull = (value: unknown): value is string | null =>
  value === null || (typeof value === "string" && /^#[0-9A-F]{8}$/.test(value));

function side(value: unknown): SideView | null {
  if (
    !isObject(value) ||
    !isHexOrNull(value.old) ||
    !isHexOrNull(value.current) ||
    typeof value.oldMixed !== "boolean" ||
    typeof value.currentMixed !== "boolean" ||
    typeof value.differs !== "boolean" ||
    typeof value.addCause !== "string" ||
    typeof value.threadsDiffer !== "boolean"
  ) {
    return null;
  }
  const thread = readThread(value.thread);
  const oldThread = readThread(value.oldThread);
  if (thread === undefined || oldThread === undefined) {
    return null;
  }
  return {
    old: value.old,
    oldMixed: value.oldMixed,
    differs: value.differs,
    current: value.current,
    currentMixed: value.currentMixed,
    addCause: value.addCause,
    thread,
    threadsDiffer: value.threadsDiffer,
    oldThread,
  };
}

/** A thread value: `null` for none, `undefined` for a wrong shape. */
function readThread(value: unknown): ThreadView | null | undefined {
  if (value === null) {
    return null;
  }
  if (
    !isObject(value) ||
    typeof value.maker !== "string" ||
    typeof value.code !== "string" ||
    !(value.name === null || typeof value.name === "string") ||
    typeof value.rgb !== "string"
  ) {
    return undefined;
  }
  return { maker: value.maker, code: value.code, name: value.name, rgb: value.rgb };
}

/** The thread's words ("Madeira Polyneon 1147"). */
export function threadWords(thread: ThreadView): string {
  return `${thread.maker} ${thread.code}`;
}

/** The hex field's tooltip and description for a paint's thread (UX notes U30), `""` for none. */
export function threadText(view: Pick<SideView, "thread" | "threadsDiffer">): string {
  if (view.threadsDiffer) {
    return "Threads differ";
  }
  return view.thread === null
    ? ""
    : `Thread: ${threadWords(view.thread)}${view.thread.name === null ? "" : `, ${view.thread.name}`}`;
}

function palette(value: unknown): PaletteView | null {
  if (
    !isObject(value) ||
    typeof value.id !== "string" ||
    typeof value.name !== "string" ||
    (value.origin !== "library" && value.origin !== "project" && value.origin !== "provided") ||
    !(value.cause === undefined || typeof value.cause === "string") ||
    !(value.group === undefined || typeof value.group === "string") ||
    !Array.isArray(value.entries)
  ) {
    return null;
  }
  const entries: PaletteEntryView[] = [];
  for (const entry of value.entries) {
    const text = (v: unknown): v is string | null => v === null || typeof v === "string";
    if (!isObject(entry) || typeof entry.hex !== "string" || !text(entry.name) || !text(entry.maker) || !text(entry.code)) {
      return null;
    }
    entries.push({ hex: entry.hex, name: entry.name, maker: entry.maker, code: entry.code });
  }
  return { id: value.id, name: value.name, origin: value.origin, cause: value.cause ?? "", group: value.group ?? "", entries };
}

/** The view of `text`, or `null` on a wrong shape. */
export function decodeColourBlocks(text: string): ColourBlocksView | null {
  let value: unknown;
  try {
    value = JSON.parse(text);
  } catch {
    return null;
  }
  if (
    !isObject(value) ||
    !Array.isArray(value.history) ||
    !value.history.every((hex) => typeof hex === "string") ||
    !Array.isArray(value.projectHistory) ||
    !value.projectHistory.every((hex) => typeof hex === "string") ||
    !Array.isArray(value.palettes) ||
    !(value.active === null || typeof value.active === "string") ||
    typeof value.unreadable !== "number" ||
    typeof value.atCap !== "boolean" ||
    typeof value.pickTarget !== "string" ||
    typeof value.pickCause !== "string"
  ) {
    return null;
  }
  const stroke = side(value.stroke);
  const fill = side(value.fill);
  const palettes = value.palettes.map(palette);
  if (!stroke || !fill || palettes.some((entry) => entry === null)) {
    return null;
  }
  return {
    stroke,
    fill,
    history: value.history as string[],
    projectHistory: value.projectHistory as string[],
    palettes: palettes as PaletteView[],
    active: value.active,
    unreadable: value.unreadable,
    atCap: value.atCap,
    pickTarget: value.pickTarget,
    pickCause: value.pickCause,
  };
}

/** The sentence of the unreadable label's tooltip and screen-reader text (criterion 21). */
export function unreadableSentence(count: number): string {
  return count === 1 ? "1 palette could not be read." : `${count} palettes could not be read.`;
}

/** The short label shown in the control row. */
export function unreadableLabel(count: number): string {
  return `${count} unreadable`;
}

/** The props of the old and current pair for one paint's view. */
export function pairOf(view: SideView): {
  old: string | null;
  oldMixed: boolean;
  current: string | null;
  currentMixed: boolean;
  differs: boolean;
  oldThread: string;
} {
  return {
    old: view.old,
    oldMixed: view.oldMixed,
    current: view.current,
    currentMixed: view.currentMixed,
    differs: view.differs,
    oldThread: view.oldThread === null ? "" : threadWords(view.oldThread),
  };
}

/** Whether a palette is a conflict copy (R6, UX notes U26): its name still ends in " (conflict)",
 * optionally followed by a number, so no flag is stored and a rename removes the mark. */
export function isConflictCopy(name: string): boolean {
  return /\(conflict\)( \d+)?$/.test(name);
}

/** A tooltip of a first line and muted lines under it. */
export interface TooltipLines {
  first: string;
  muted: string[];
}

/** What a cell's name and tooltip are made of; history cells have no thread. */
export type LabelledEntry = Pick<PaletteEntryView, "hex" | "name"> & Partial<Pick<PaletteEntryView, "maker" | "code">>;

/** The thread an entry names ("Madeira Polyneon 1147"), `""` for none (UX notes U30). */
function threadOf(entry: LabelledEntry): string {
  return [entry.maker ?? "", entry.code ?? ""].filter((part) => part !== "").join(" ");
}

/** The accessible name of a palette cell: name, thread, hex, as far as the entry has them
 * (criterion 47, UX notes U24, U30). */
export function entryLabel(entry: LabelledEntry): string {
  return [entry.name ?? "", threadOf(entry), entry.hex].filter((part) => part !== "").join(", ");
}

/** A palette cell's tooltip: the first of name, thread and hex, the rest muted (UX notes U24, U30). */
export function entryTooltipLines(entry: LabelledEntry): TooltipLines {
  const [first, ...muted] = [entry.name ?? "", threadOf(entry), entry.hex].filter((part) => part !== "");
  return { first, muted };
}

/** Why Add to my palettes is inert, `""` when it acts (UX notes U22): only a project copy can be
 * added, and only below the palette limit. */
export function addToMineCause(
  palette: Pick<PaletteView, "origin" | "cause"> | null,
  atCap: boolean,
): string {
  if (palette === null) {
    return "No palette";
  }
  if (palette.origin === "library") {
    return "Already in my palettes";
  }
  if (palette.origin === "provided") {
    return palette.cause;
  }
  return atCap ? "Delete a palette first" : "";
}

/** The palette button's tooltip (UX notes U22, U26): the name when it is cut or the palette has a
 * mark, and the mark's line muted; `null` for a plain palette whose name fits. */
export function paletteTooltipLines(
  palette: Pick<PaletteView, "name" | "origin" | "cause">,
  cut: boolean,
): TooltipLines | null {
  const mark = palette.origin !== "library" ? palette.cause : isConflictCopy(palette.name) ? "Conflict copy" : "";
  if (!cut && mark === "") {
    return null;
  }
  return { first: palette.name, muted: mark === "" ? [] : [mark] };
}
