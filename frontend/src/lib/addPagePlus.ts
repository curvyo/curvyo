// The Add page plus on the canvas (`specs/7v46-add-page-plus`): the slot the session names, the
// pixel rules of the control and the kind the picker offers first. Pure, so the rules are tested
// without a browser; `AddPageGroup` shares the stored kind and the machine rule.
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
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

/** The machine the panel's group would preselect for a kind's list: the `chosen` one, else the
 * first; empty for a kind without a list. */
export function chosenMachine(list: MachineProfileRow[]): MachineProfileRow | null {
  return list.find((p) => p.chosen) ?? list[0] ?? null;
}

/** The machine a kind's row shows and adds with (criterion 40): the one remembered for the kind
 * (`curvyo.addPage.machine.<kind>`) while the list still has it, else the `chosen` one, else the
 * first; `null` for an empty list. */
export function shownMachine(list: MachineProfileRow[], stored: string | null): MachineProfileRow | null {
  return list.find((p) => p.id === stored) ?? chosenMachine(list);
}

/** The kind the list (and the group) focuses first: the stored one if it is offered, else Drawing. */
export function firstKind(kinds: PageKindEntry[], stored: string | null): string {
  return kinds.some((k) => k.id === stored) ? (stored as string) : "drawing";
}

/** Whether a kind's page has a machine (every output kind). */
export function hasMachine(kind: PageKindEntry): boolean {
  return kind.workbench === "manufacturing";
}

/** What a row adds for `kind`: its shown machine (null for a kind without one or an empty list). */
export function machineOfKind(
  kind: PageKindEntry,
  profilesOf: (id: string) => MachineProfileRow[],
  storedOf: (id: string) => string | null = () => null,
): MachineProfileRow | null {
  return hasMachine(kind) ? shownMachine(profilesOf(kind.id), storedOf(kind.id)) : null;
}

/** The sizes of the Add page list (UX notes §3.1), px: fine pointer, coarse pointer. */
export const LIST_WIDTH_PX = 176;
export const LIST_GAP_PX = 4;
export const LIST_BOX_PX = 6;
export const LIST_INSET_PX = 8;
const kindRowPx = (coarse: boolean) => (coarse ? 44 : 36);
const machineLinePx = (coarse: boolean) => (coarse ? 36 : 24);
const reservePx = (coarse: boolean) => (coarse ? 100 : 84);

/** The height of the list box: border and padding, a row per kind, a machine line per output kind. */
export function listHeight(kinds: number, outputs: number, coarse: boolean): number {
  return LIST_BOX_PX + kinds * kindRowPx(coarse) + outputs * machineLinePx(coarse);
}

/** The room the block needs on screen: the plus, the gap, the list and the reserve for an open
 * machine list (only when some kind has a machine). */
export function blockHeight(kinds: number, outputs: number, coarse: boolean): number {
  const plus = coarse ? PLUS_COARSE_PX : PLUS_PX;
  return plus + LIST_GAP_PX + listHeight(kinds, outputs, coarse) + (outputs > 0 ? reservePx(coarse) : 0);
}

/** The plus and, when the slot has room, the list under it (criteria 29, 30, 36). The list shows
 * only when the part of the slot in view, inset by 8 px, is at least 176 px wide and holds the whole
 * block; otherwise the plus is drawn alone (as `plusBox`). The block is centred in that part and the
 * reserve lies under the list, so an open machine list never moves the rows above it. */
export function plusLayout(
  slot: AddPageSlot | null,
  coarse: boolean,
  view: { width: number; height: number },
  before: number,
  kinds: number,
  outputs: number,
): { plus: { left: number; top: number; size: number }; list: { left: number; top: number; width: number; height: number } | null } | null {
  const alone = plusBox(slot, coarse, view, before);
  if (alone === null || slot === null) return null;
  const x0 = Math.max(slot.screenX, 0) + LIST_INSET_PX;
  const x1 = Math.min(slot.screenX + slot.screenWidth, view.width) - LIST_INSET_PX;
  const y0 = Math.max(slot.screenY, 0) + LIST_INSET_PX;
  const y1 = Math.min(slot.screenY + slot.screenHeight, view.height) - LIST_INSET_PX;
  const need = blockHeight(kinds, outputs, coarse);
  if (kinds === 0 || x1 - x0 < LIST_WIDTH_PX || y1 - y0 < need) return { plus: alone, list: null };
  const size = coarse ? PLUS_COARSE_PX : PLUS_PX;
  const top = y0 + (y1 - y0 - need) / 2;
  const centre = (x0 + x1) / 2;
  return {
    plus: { left: centre - size / 2, top, size },
    list: { left: centre - LIST_WIDTH_PX / 2, top: top + size + LIST_GAP_PX, width: LIST_WIDTH_PX, height: listHeight(kinds, outputs, coarse) },
  };
}

/** The size on screen a slot needs for the list to show (the room rule plus the 8 px insets):
 * `show_add_page_slot` keeps the zoom when the slot already has it. */
export function listRoom(kinds: number, outputs: number, coarse: boolean): { width: number; height: number } {
  return { width: LIST_WIDTH_PX + 2 * LIST_INSET_PX, height: blockHeight(kinds, outputs, coarse) + 2 * LIST_INSET_PX };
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
