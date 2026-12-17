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

/** The plus is 40 px, 48 px on a coarse pointer (UX notes §2). */
export const PLUS_PX = 40;
export const PLUS_COARSE_PX = 48;
/** Under this many pixels the plus is not drawn, so it never covers a neighbour page (§1.1). */
export const PLUS_MIN_PX = 24;

/** The plus keeps this many pixels from the page before its slot. */
export const PLUS_GAP_PX = 8;

/** Where and how large the plus is drawn, `null` when it is not: `min(40 px, the slot's shorter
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

/** The glyph size of a plus of `size` px: 24, or 20 under 32 px, 16 under 28 px. */
export function plusGlyph(size: number): number {
  return size < 28 ? 16 : size < 32 ? 20 : 24;
}

/** The machine the panel's group would preselect for a kind's list: the `chosen` one, else the
 * first; empty for a kind without a list. */
export function chosenMachine(list: MachineProfileRow[]): MachineProfileRow | null {
  return list.find((p) => p.chosen) ?? list[0] ?? null;
}

/** The kind the picker (and the group) focuses first: the stored one if it is offered, else Drawing. */
export function firstKind(kinds: PageKindEntry[], stored: string | null): string {
  return kinds.some((k) => k.id === stored) ? (stored as string) : "drawing";
}

/** What the picker adds for `kind`: its machine id (empty for a kind without one). */
export function machineOfKind(
  kind: PageKindEntry,
  profilesOf: (id: string) => MachineProfileRow[],
): MachineProfileRow | null {
  return kind.workbench === "manufacturing" ? chosenMachine(profilesOf(kind.id)) : null;
}

/** Where focus goes in the picker for `key` from item `index` of `count`: Tab and Shift+Tab move
 * like Down and Up and stop at the ends (UX notes §1.3); `null` for a key that does not move. */
export function pickerTarget(key: string, shift: boolean, index: number, count: number): number | null {
  const step =
    key === "ArrowDown" || (key === "Tab" && !shift) ? 1 : key === "ArrowUp" || (key === "Tab" && shift) ? -1 : 0;
  if (key === "Home") return 0;
  if (key === "End") return count - 1;
  if (step === 0) return null;
  return Math.max(0, Math.min(count - 1, index + step));
}
