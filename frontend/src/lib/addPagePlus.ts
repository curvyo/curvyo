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

/** Where and how large the plus is drawn, `null` when it is not: `min(40 px, the slot's shorter
 * side)`, hidden under 24 px and when the slot lies outside the view (`0098` §5 for the rule). */
export function plusBox(
  slot: AddPageSlot | null,
  coarse: boolean,
  view: { width: number; height: number },
): { left: number; top: number; size: number } | null {
  if (slot === null) return null;
  const size = Math.min(coarse ? PLUS_COARSE_PX : PLUS_PX, slot.screenWidth, slot.screenHeight);
  if (!(size >= PLUS_MIN_PX)) return null;
  const outside =
    slot.screenX + slot.screenWidth <= 0 ||
    slot.screenY + slot.screenHeight <= 0 ||
    slot.screenX >= view.width ||
    slot.screenY >= view.height;
  if (outside) return null;
  return {
    left: slot.screenX + (slot.screenWidth - size) / 2,
    top: slot.screenY + (slot.screenHeight - size) / 2,
    size,
  };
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
