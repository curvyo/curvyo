// The Add page plus on the canvas (`specs/7v46-add-page-plus`): the slot the session names, the
// pixel rules of the control and the kind the picker offers first. Pure, so the rules are tested
// without a browser; the row list is built from the same kinds and machine lists the panel's
// Add page group uses.
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import type { MachineSection } from "@/lib/machinesView";
import type { PageKindEntry } from "@/workbenches/registry";

/** The place Add page puts the next page: mm and screen px (`add_page_slot_json`). */
export interface AddPageSlot {
  x: number;
  y: number;
  width: number;
  height: number;
  screenX: number;
  screenY: number;
  screenWidth: number;
  screenHeight: number;
}

/** The slot of the session's JSON, `null` for no slot (no page, a view-only document, a drag). */
export function readSlot(json: string): AddPageSlot | null {
  return JSON.parse(json) as AddPageSlot | null;
}

/** The plus is 64 px, 72 px on a coarse pointer (UX notes §2; customer 2026-12-17: "too small"). */
export const PLUS_PX = 64;
export const PLUS_COARSE_PX = 72;
/** Under this many pixels the plus is not drawn, so it never covers a neighbour page (§1.1). */
export const PLUS_MIN_PX = 24;

/** The plus keeps this many pixels from the page before its slot. */
export const PLUS_GAP_PX = 8;

/** Where and how large the plus is drawn, `null` when it is not: `min(64 px, the slot's shorter
 * side)`, hidden under 24 px (`0098` §5 for the rule). `before` is the screen x of the right edge
 * of the page the slot follows in its row (the slot's own x for none): the plus may sit in the
 * gap after that page, so at a zoom where the slot lies past the view's right edge it stays
 * beside the last page (customer 2026-12-17: "next to the page"). Hidden when neither the gap nor
 * the slot is in view. */
export function plusBox(
  slot: AddPageSlot | null,
  coarse: boolean,
  view: { width: number; height: number },
  before: number = slot?.screenX ?? 0,
): { left: number; top: number; size: number } | null {
  if (slot === null) return null;
  const size = Math.min(coarse ? PLUS_COARSE_PX : PLUS_PX, slot.screenWidth, slot.screenHeight);
  if (!(size >= PLUS_MIN_PX)) return null;
  const slotEnd = slot.screenX + slot.screenWidth;
  const low = Math.min(before + PLUS_GAP_PX, slot.screenX);
  const outside =
    slotEnd <= 0 || slot.screenY + slot.screenHeight <= 0 || low >= view.width || slot.screenY >= view.height;
  if (outside) return null;
  return {
    left: Math.max(low, Math.min(centredInView(slot.screenX, slotEnd, view.width, size), view.width - size, slotEnd - size)),
    top: Math.max(slot.screenY, Math.min(centredInView(slot.screenY, slot.screenY + slot.screenHeight, view.height, size), view.height - size, slot.screenY + slot.screenHeight - size)),
    size,
  };
}

/** The start of a `size` box centred in the part of `[start, end]` inside `[0, view]`; the view's
 * far edge when that part is empty (the range lies past it). */
function centredInView(start: number, end: number, view: number, size: number): number {
  const low = Math.max(start, 0);
  const high = Math.min(end, view);
  return high > low ? (low + high - size) / 2 : view - size;
}

/** The right edge of the page `slot` follows in its row: the largest right edge left of the slot
 * among the pages beside it; the slot's own x for none. */
export function edgeBefore(
  slot: AddPageSlot | null,
  pages: { screenX: number; screenY: number; screenWidth: number; screenHeight: number }[],
): number {
  if (slot === null) return 0;
  let edge = -Infinity;
  for (const p of pages) {
    const right = p.screenX + p.screenWidth;
    const beside = p.screenY < slot.screenY + slot.screenHeight && p.screenY + p.screenHeight > slot.screenY;
    if (beside && right <= slot.screenX + 0.5 && right > edge) edge = right;
  }
  return edge === -Infinity ? slot.screenX : edge;
}

/** The glyph size of a plus of `size` px: 32 at 2 px from 56 px (the one exception to the 1.5 px
 * rule, UX notes §2), 24 from 32 px, 20 under 32 px, 16 under 28 px. */
export function plusGlyph(size: number): { size: number; stroke: number } {
  return size >= 56 ? { size: 32, stroke: 2 } : size >= 32 ? { size: 24, stroke: 1.5 } : { size: size < 28 ? 16 : 20, stroke: 1.5 };
}

/** Whether a kind's page has a machine (every output kind). */
export function hasMachine(kind: PageKindEntry): boolean {
  return kind.workbench === "manufacturing";
}

/** A machine an Add page row can add with: its profile id (what `add_page_of_kind` takes) and name. */
export interface AddMachine {
  id: string;
  name: string;
}

/** The maker's own machines of the kind `process` (Proposal, customer: "if there is no machine, it
 * does not show"): the Machines tab's rows with `builtin === false` of the section whose process is
 * the kind's id. A row's id is the profile id the Machines tab's own Add page passes. */
export function ownMachines(sections: MachineSection[] | undefined, process: string): AddMachine[] {
  return (sections ?? [])
    .filter((s) => s.process === process)
    .flatMap((s) => s.rows.filter((r) => !r.builtin).map((r) => ({ id: r.id, name: r.name })));
}

/** One row of the Add page list: a kind, or a kind with one of its machines. */
export interface AddRow {
  /** Unique within the list: the kind, or kind and machine id. */
  key: string;
  kind: PageKindEntry;
  /** The machine this row adds with; `null` for Drawing and Sketch. */
  machine: AddMachine | null;
  /** The row's text: the kind word, or the machine name only. */
  text: string;
}

/** The rows of the list (criterion 29): the kinds in their order, a kind without a machine as one
 * row, an output kind as one row per configured machine (none for an empty list). */
export function buildRows(kinds: PageKindEntry[], profilesOf: (kind: string) => AddMachine[]): AddRow[] {
  return kinds.flatMap((kind): AddRow[] =>
    hasMachine(kind)
      ? profilesOf(kind.id).map((m) => ({ key: `${kind.id}\u0000${m.id}`, kind, machine: m, text: m.name }))
      : [{ key: kind.id, kind, machine: null, text: kind.label }],
  );
}

/** What is remembered of the last row pressed: its kind and machine id ("" for none). */
export interface StoredRow {
  kind: string;
  profile: string;
}

/** The marked row (criterion 32): the remembered one while it exists, else the first row of its
 * kind, else Drawing, else the first row; `null` for no rows. */
export function rememberedRow(rows: AddRow[], stored: StoredRow | null): AddRow | null {
  const exact = rows.find((r) => r.kind.id === stored?.kind && (r.machine?.id ?? "") === stored.profile);
  return exact ?? rows.find((r) => r.kind.id === stored?.kind) ?? rows.find((r) => r.kind.id === "drawing") ?? rows[0] ?? null;
}

/** The storage form of a row: `kind|machine id`. */
export function encodeRow(row: StoredRow): string {
  return `${row.kind}|${row.profile}`;
}

/** The row a stored string names; `null` for none or a malformed one. */
export function decodeRow(text: string | null): StoredRow | null {
  if (text === null) return null;
  const at = text.indexOf("|");
  return at < 0 ? null : { kind: text.slice(0, at), profile: text.slice(at + 1) };
}

/** The sizes of the Add page box (UX notes §3.1), px. */
export const BOX_WIDTH_PX = 232;
export const BOX_PAD_PX = 8;
export const BOX_GAP_PX = 6;
export const BOX_MAX_ROWS = 10;
export const BOX_INSET_PX = 8;
export const rowPx = (coarse: boolean) => (coarse ? 44 : 32);
const plusPx = (coarse: boolean) => (coarse ? PLUS_COARSE_PX : PLUS_PX);

/** The box's height: padding, the plus, the gap, at most 10 rows, padding. */
export function boxHeight(rows: number, coarse: boolean): number {
  return 2 * BOX_PAD_PX + plusPx(coarse) + BOX_GAP_PX + Math.min(rows, BOX_MAX_ROWS) * rowPx(coarse);
}

/** The room on screen a slot needs for the box (the box plus 8 px each side):
 * `show_add_page_slot` keeps the zoom when the slot already has it. */
export function listRoom(rows: number, coarse: boolean): { width: number; height: number } {
  return { width: BOX_WIDTH_PX + 2 * BOX_INSET_PX, height: boxHeight(rows, coarse) + 2 * BOX_INSET_PX };
}

export interface PlusLayout {
  /** The plus button: the box's inner width wide inside the box, a square tile alone. */
  plus: { left: number; top: number; width: number; height: number; size: number };
  /** The box when the slot has room, else `null` (the plus alone). */
  box: { left: number; top: number; width: number; height: number } | null;
}

/** The plus and, when the slot has room, the box around it (criteria 29, 30, 36). The box shows
 * only when the part of the slot at least 8 px inside the view's edges is at least 232 px wide and as high as the
 * box; its top-left corner lies on the slot's, moved right and down just enough to lie inside that
 * part. A slot the view cuts off at its right edge keeps the box in the gap after the last page
 * (`before`), clamped inside the view. Otherwise the plus is drawn alone (as `plusBox`). */
export function plusLayout(
  slot: AddPageSlot | null,
  coarse: boolean,
  view: { width: number; height: number },
  before: number,
  rows: number,
): PlusLayout | null {
  const alone = plusBox(slot, coarse, view, before);
  if (alone === null || slot === null) return null;
  const tile = { ...alone, width: alone.size, height: alone.size };
  const y0 = Math.max(slot.screenY, BOX_INSET_PX);
  const y1 = Math.min(slot.screenY + slot.screenHeight, view.height - BOX_INSET_PX);
  const height = boxHeight(rows, coarse);
  if (rows === 0 || y1 - y0 < height) return { plus: tile, box: null };
  const right = view.width - BOX_INSET_PX;
  const slotEnd = slot.screenX + slot.screenWidth;
  let x0 = Math.max(slot.screenX, BOX_INSET_PX);
  // A slot the view cuts off at its right edge: the box stands in the gap after the last page,
  // 8 px from it, as far right as the view allows (customer 2026-12-17: it must not vanish).
  if (slotEnd > right && right - x0 < BOX_WIDTH_PX) x0 = Math.max(Math.min(before + PLUS_GAP_PX, slot.screenX), BOX_INSET_PX);
  const x1 = Math.min(slotEnd, right);
  if (x1 - x0 < BOX_WIDTH_PX) return { plus: tile, box: null };
  const left = Math.min(Math.max(slot.screenX, x0), x1 - BOX_WIDTH_PX);
  const top = Math.min(Math.max(slot.screenY, y0), y1 - height);
  const size = plusPx(coarse);
  return {
    plus: { left: left + BOX_PAD_PX, top: top + BOX_PAD_PX, width: BOX_WIDTH_PX - 2 * BOX_PAD_PX, height: size, size },
    box: { left, top, width: BOX_WIDTH_PX, height },
  };
}

/** Where focus goes in the list for `key` from button `index` of `count`: Up and Down move, Home
 * and End jump, and the ends stop (no wrap; UX notes §3.4); `null` for a key that does not move. */
export function listTarget(key: string, index: number, count: number): number | null {
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  if (key === "ArrowDown") return Math.min(count - 1, index + 1);
  if (key === "ArrowUp") return Math.max(0, index - 1);
  return null;
}

/** The work area line of a machine row: "400 × 300 mm". */
export const workArea = (p: MachineProfileRow) => `${p.width} × ${p.height} mm`;
