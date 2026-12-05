/**
 * The decoders of the generator presets' views (`specs/0151-generator-ui-polish` slice 3): the
 * preset row of the Generator block (`generator_presets_json`) and the Library's Generators set
 * (`library_generators_json`), every field checked at runtime; a wrong shape decodes to `null`
 * (the row is not drawn) rather than a guess. Every text is formatted in Rust.
 */

export interface PresetRowItem {
  id: string;
  name: string;
  /** The values that differ from the factory value, or the code's content first. */
  line: string;
  /** Whether the preset keeps a code text (the "contains the code text" note while synced). */
  content: boolean;
}

/** The preset row of one Generator block. */
export interface PresetRowView {
  kind: string;
  /** The applied preset's name, else "Custom". */
  label: string;
  applied: string | null;
  /** Whether the kind has a text value: Save and Update offer "Keep the content". */
  content: boolean;
  /** Whether "Keep the content" starts on: off for a secret (a Wi-Fi code, `0170` criterion 11b). */
  keepDefault: boolean;
  rows: PresetRowItem[];
  /** "No gear presets yet." */
  empty: string;
  /** "Gear presets", the list's accessible name. */
  listName: string;
}

/** One preset in the Library's Generators set; `disabled` names why it cannot be used. */
export interface LibraryPresetItem extends PresetRowItem {
  disabled: string | null;
}

/** One tile of the Library's Generators set: a kind with its presets (`kind: ""` holds the
 * records of kinds this build lacks or cannot read). */
export interface GeneratorTile {
  kind: string;
  label: string;
  disabled: string | null;
  presets: LibraryPresetItem[];
}

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return null;
  }
}

function item(value: unknown): PresetRowItem | null {
  if (
    !isObject(value) ||
    typeof value.id !== "string" ||
    typeof value.name !== "string" ||
    typeof value.line !== "string" ||
    typeof value.content !== "boolean"
  ) {
    return null;
  }
  return { id: value.id, name: value.name, line: value.line, content: value.content };
}

/** The preset row of `text`, or `null` without a block or on a wrong shape. */
export function decodePresetRow(text: string): PresetRowView | null {
  const value = parse(text);
  if (
    !isObject(value) ||
    typeof value.kind !== "string" ||
    typeof value.label !== "string" ||
    !(value.applied === null || typeof value.applied === "string") ||
    typeof value.content !== "boolean" ||
    !Array.isArray(value.rows) ||
    typeof value.empty !== "string" ||
    typeof value.list_name !== "string"
  ) {
    return null;
  }
  const rows: PresetRowItem[] = [];
  for (const row of value.rows) {
    const decoded = item(row);
    if (decoded === null) {
      return null;
    }
    rows.push(decoded);
  }
  return {
    kind: value.kind,
    label: value.label,
    applied: value.applied,
    content: value.content,
    // A build that does not send it keeps the content, as before.
    keepDefault: value.keep_default !== false,
    rows,
    empty: value.empty,
    listName: value.list_name,
  };
}

/** The Library's Generators set of `text`; an empty set on a wrong shape. */
export function decodeGeneratorTiles(text: string): GeneratorTile[] {
  const value = parse(text);
  if (!Array.isArray(value)) {
    return [];
  }
  const tiles: GeneratorTile[] = [];
  for (const tile of value) {
    if (
      !isObject(tile) ||
      typeof tile.kind !== "string" ||
      typeof tile.label !== "string" ||
      !(tile.disabled === null || typeof tile.disabled === "string") ||
      !Array.isArray(tile.presets)
    ) {
      return [];
    }
    const presets: LibraryPresetItem[] = [];
    for (const preset of tile.presets) {
      const decoded = item(preset);
      if (decoded === null || !isObject(preset)) {
        return [];
      }
      const disabled = preset.disabled;
      presets.push({ ...decoded, disabled: typeof disabled === "string" ? disabled : null });
    }
    tiles.push({ kind: tile.kind, label: tile.label, disabled: tile.disabled, presets });
  }
  return tiles;
}

/** The answer of a preset command: its error, or `null` when it went through. */
export function presetError(text: string): string | null {
  const value = parse(text);
  return isObject(value) && typeof value.error === "string" ? value.error : null;
}

/** The notice of an apply that changed values to fit, `""` for none. */
export function presetNotice(text: string): string {
  const value = parse(text);
  return isObject(value) && typeof value.notice === "string" ? value.notice : "";
}

/** One write the session asks for (`take_generator_preset_writes`). */
export type PresetWrite = { op: "write"; id: string; text: string } | { op: "remove"; id: string };

/** Decodes the session's write list; anything else is no write. */
export function decodePresetWrites(text: string): PresetWrite[] {
  const parsed = parse(text);
  return Array.isArray(parsed) ? (parsed as PresetWrite[]) : [];
}

/** The drawing of a kind's Library tile (`library_generator_ghost_json`): path data in
 * millimetres from the origin and the size of its box. */
export interface GhostDrawing {
  d: string;
  width: number;
  height: number;
}

/** Decodes a tile drawing; `null` for no drawing (a Box from path, an unknown kind) or a wrong shape. */
export function decodeGhost(text: string): GhostDrawing | null {
  const value = parse(text);
  if (
    !isObject(value) ||
    typeof value.d !== "string" ||
    typeof value.width !== "number" ||
    typeof value.height !== "number" ||
    !(value.width > 0) ||
    !(value.height > 0)
  ) {
    return null;
  }
  return { d: value.d, width: value.width, height: value.height };
}

/** Whether a press on a Library row places: a second press of a double-click does not, so a
 * double-click places one object (the pointer's first press did). A press that was a drag (the
 * pointer moved more than `slop` px between press and release) never places; the drop did. */
export function pressPlaces(detail: number, moved: number, slop = 4): boolean {
  return detail <= 1 && moved <= slop;
}
