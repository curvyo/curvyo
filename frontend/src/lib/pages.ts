import type { SketchRow } from "@/lib/sketchPages";

/** Plain display data produced by the Rust page controller. */
export interface PageRow {
  id: string;
  name: string;
  /** "From Box job › Lid" for an imported page (`specs/0137` criterion 7). */
  cameFrom?: string | null;
  size: string;
  active: boolean;
  frameOnly: boolean;
  /** `drawing`, `sketch`, an output process id or `unknown` (`specs/0098` criterion 6). */
  kind: string;
  /** The kind word of the chip. */
  kindWord: string;
  /** The Lucide name of the chip's glyph. */
  kindIcon: string;
  /** An output page whose extension is switched off. */
  kindOff: boolean;
  /** The page's size comes from its machine or its kind is unknown: no size fields. */
  fixedSize: boolean;
  /** The machine name of a laser page's copy, `null` on another page. */
  machine: string | null;
  /** The full id of a laser page's manufacturing, `null` on another page. */
  manufacturing: string | null;
  x: number;
  y: number;
  screenX: number;
  screenY: number;
  screenWidth: number;
  screenHeight: number;
  /** A sketch page's state and clone count (`specs/0099` criteria 14, 16), `null` otherwise. */
  sketch: SketchRow | null;
  /** The page a page-row drag would drop onto now (its frame cue, UX notes §2). */
  dropTarget: boolean;
  /** A laser page's Operations view toggle: pressed or not (`specs/0111` criterion 15); `null` on
   * any other page. */
  operationsView?: boolean | null;
  /** The same label's Toolpath view toggle (`specs/0029` criterion 8): pressed or not; `null` on
   * any other page. Exclusive with the Operations view. */
  toolpathView?: boolean | null;
  /** A move-only selection's object belongs here: the label is semibold (`specs/0106` UX §2). */
  home?: boolean;
}
export function readPages(json: string): PageRow[] {
  return JSON.parse(json) as PageRow[];
}

/** How a screen reader reads a page: "Keychain, drawing page" (`specs/0098` UX notes §1). */
export function pageReading(name: string, word: string): string {
  return `${name}, ${word.toLowerCase()} page`;
}

/** Whether the page label draws the Operations view toggle: a laser page only, `operationsView`
 * is pressed or not there and `null` elsewhere (`specs/0111` criterion 15). */
export function operationsToggle(page: PageRow): { pressed: boolean } | null {
  return typeof page.operationsView === "boolean" ? { pressed: page.operationsView } : null;
}

/** The accessible name and tooltip of the toggle; the pressed state is `aria-pressed`. */
export const OPERATIONS_VIEW_NAME = "Operations view";

/** Whether the page label draws the Toolpath view toggle after the Operations view toggle. */
export function toolpathToggle(page: PageRow): { pressed: boolean } | null {
  return typeof page.toolpathView === "boolean" ? { pressed: page.toolpathView } : null;
}

/** The accessible name and tooltip of the Toolpath view toggle. */
export const TOOLPATH_VIEW_NAME = "Toolpath view";

/** The page label's height and its gap to the frame or to a bar above it, px. */
export const PAGE_LABEL_HEIGHT = 16;
export const PAGE_LABEL_GAP = 4;

/** Where a page's name label sits, as its top relative to the page frame: always 20 px above the
 * frame, so it moves with its page and is never pushed into the frame (customer 2026-12; this
 * replaces `specs/0164` F50's "below the bar" placement). */
export const PAGE_LABEL_TOP = -(PAGE_LABEL_HEIGHT + PAGE_LABEL_GAP);

/** What the page label draws of the controls after the view toggles (`specs/7v46-add-page-plus`
 * criterion 41, UX notes §7.2). `machine` is `null` for none, else the width of its text in px (0:
 * the glyph alone). */
export interface LabelControls {
  machine: { text: number } | null;
  rename: boolean;
  remove: boolean;
}

const NAME_FLOOR = 36;
const LABEL_GAP = 6;
const TOGGLE_PX = 24;
/** The machine button's room besides its text: 4 + 16 + 4 + text + 4 + 12 + 4. */
const MACHINE_FRAME = 44;
const MACHINE_TEXT_MAX = 160;
const MACHINE_TEXT_FLOOR = 48;
/** The frame width from which the label draws the controls at all (the word of the chip shows). */
export const LABEL_CONTROLS_MIN_WIDTH = 96;

/**
 * Which controls fit in a frame `width` px wide, by the fixed hide order: the name keeps a floor of
 * 36 px, then the machine text shrinks to 48 px, then Delete goes, then Rename, then the machine
 * button keeps its glyph only, then no control (a drawing or sketch page skips the machine steps).
 * Pure: `chip` is the kind chip's width, `toggles` the number of view toggles, `machineText` the
 * measured machine name (`null` on a page without a machine).
 */
export function labelControls({
  width,
  chip,
  toggles,
  machineText,
  canDelete,
  coarse,
}: {
  width: number;
  chip: number;
  toggles: number;
  machineText: number | null;
  canDelete: boolean;
  coarse: boolean;
}): LabelControls {
  const none: LabelControls = { machine: null, rename: false, remove: false };
  if (width < LABEL_CONTROLS_MIN_WIDTH) return none;
  const button = coarse ? 32 : 24;
  const base = NAME_FLOOR + LABEL_GAP + chip + toggles * (LABEL_GAP + TOGGLE_PX);
  const full = machineText === null ? 0 : Math.min(Math.ceil(machineText), MACHINE_TEXT_MAX);
  const floor = Math.min(full, MACHINE_TEXT_FLOOR);
  const control = LABEL_GAP + button;
  const machineAt = (text: number) => (machineText === null ? 0 : LABEL_GAP + MACHINE_FRAME + text);
  // Each step: the controls it keeps and the smallest width it needs.
  const steps: { machine: boolean; rename: boolean; remove: boolean }[] = [
    { machine: machineText !== null, rename: true, remove: canDelete },
    { machine: machineText !== null, rename: true, remove: false },
    { machine: machineText !== null, rename: false, remove: false },
  ];
  for (const step of steps) {
    const rest = (step.rename ? control : 0) + (step.remove ? control : 0);
    const need = base + (step.machine ? machineAt(floor) : 0) + rest;
    if (width < need) continue;
    const text = step.machine ? Math.min(full, width - (base + machineAt(0) + rest)) : 0;
    return { machine: step.machine ? { text } : null, rename: step.rename, remove: step.remove };
  }
  if (machineText !== null && width >= base + LABEL_GAP + button) return { machine: { text: 0 }, rename: false, remove: false };
  return none;
}
