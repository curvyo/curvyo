// Where the focus goes when the "Change address..." form closes (`specs/yccg-cloud/ux-notes.md`
// 3.3): back to the button that opened it after Escape or Cancel; after a change that went
// through, the notice is gone, so it goes to the own row's details button, else Add device (the
// rule after a Remove).

/** `was` and `now`: whether the form was and is open; `stillPlain`: a notice is still shown. */
export function focusAfterForm(was: boolean, now: boolean, stillPlain: boolean): "change-button" | "own-row" | "" {
  if (!was || now) {
    return "";
  }
  return stillPlain ? "change-button" : "own-row";
}

/** The focus after OK on the "deleted" alert of My devices (b2b UX review M5): the alert and its
 * button are gone, so it goes to Add device, the next step in "Only this device".
 * `was` and `now`: whether the alert showed before and shows now. */
export function focusAfterDeletedAlert(was: boolean, now: boolean): "add" | "" {
  return was && !now ? "add" : "";
}

/** What the recovery code's focus rule looks at (`specs/yccg-cloud/ux-notes.md` 17.2, 17.3). */
export interface RecoveryFocus {
  open: boolean;
  removing: boolean;
  leaving: boolean;
  /** The Recovery code rows shown. */
  rows: number;
  /** The last Remove was refused: its line stays, the code too. */
  refused: boolean;
  /** A Remove of this device started and its row has not left yet. */
  pending: boolean;
}

/**
 * The Make / New recovery code button takes the focus back: its form closed (Cancel, Escape,
 * Save), or this device's Remove took the code out. The row leaves with the group's update and the
 * removal flag ends with the record's deletion, in either order, so a Remove stays `pending` until
 * the last row left (b4a UX review 2, M1). A refused Remove keeps the code and its line, Leave takes
 * the code out on its way out of the group, and another device's removal is not this one's to
 * answer: the focus stays.
 */
export function recoveryFocusStep(was: RecoveryFocus, now: Omit<RecoveryFocus, "pending">): { focus: boolean; pending: boolean } {
  if (was.open && !now.open) {
    return { focus: true, pending: false };
  }
  const pending = (was.pending || (now.removing && !now.leaving)) && !now.refused && !now.leaving;
  if (pending && was.rows > 0 && now.rows === 0) {
    return { focus: true, pending: false };
  }
  return { focus: false, pending };
}

/** Where the focus is relative to the own device row. */
export type FocusSpot = "body" | "own-row" | "other";

/** How long a restored browser keeps looking for its own row (ms). */
const OWN_ROW_MS = 10_000;

/**
 * After a restore or a pairing the own row takes the focus (0096 4.4, ux-notes 17.5): the row is
 * rebuilt when its member arrives and when its workspace lines come, which drops the focus to the
 * page, so the focus is given again while it is on the page or on the row's Leave and the row's
 * details button exists. The person moving it elsewhere ends the search (b4a UX review 2, M1).
 */
export function ownRowFocus(facts: {
  pending: boolean;
  active: FocusSpot;
  targetExists: boolean;
  targetIsActive: boolean;
  /** The target is the details button, not Leave. */
  targetIsDetails: boolean;
  elapsedMs: number;
}): { focus: boolean; pending: boolean } {
  const { pending, active, targetExists, targetIsActive, targetIsDetails, elapsedMs } = facts;
  if (!pending || active === "other" || elapsedMs > OWN_ROW_MS) {
    return { focus: false, pending: false };
  }
  if (targetIsActive && targetIsDetails) {
    return { focus: false, pending: false };
  }
  if (targetExists && !targetIsActive && (active === "body" || targetIsDetails)) {
    return { focus: true, pending: true };
  }
  return { focus: false, pending: true };
}

/**
 * The focus after the code-only form ("Use the recovery code") closed: the browser is a member
 * already, so no pairing transition moves the focus, and the form (with the focused Restore) is
 * gone; the own row takes it as after a first restore (b4a UX review 3, N1). Cancel and Escape
 * close the form with no restore running and put the focus back on the button themselves.
 */
export function focusAfterCodeOnlyForm(was: boolean, now: boolean, running: boolean): "own-row" | "" {
  return was && !now && running ? "own-row" : "";
}

/**
 * The focus after Leave my devices went through: the row and its button are gone, so it goes to
 * Add device, the first control of My devices in "Only this device" (b4a UX review 3, N4). A removal
 * from another device shows its alert with OK and is not this device's act.
 */
export function focusAfterLeave(wasPaired: boolean, paired: boolean, removed: boolean): "add" | "" {
  return wasPaired && !paired && !removed ? "add" : "";
}

/**
 * Where a focus meant for Add device lands (UX review b4b pass 4, minor 4): Add device when it is
 * drawn and enabled; otherwise (a browser in no group, where it is greyed, or a deleted group's
 * alert, where it is not drawn) the first enabled control of My devices, and the block's heading
 * when it has none. Applies to the focus after OK on the deleted alert, after Leave and after the
 * last Remove.
 */
export function addFocusTarget(addEnabled: boolean, enabledControl: boolean): "add" | "first-enabled" | "heading" {
  if (addEnabled) {
    return "add";
  }
  return enabledControl ? "first-enabled" : "heading";
}

/**
 * What takes the focus on the own row after a restore or a pairing (UX review b4b pass 5, minor 2;
 * ux-notes 17.5 "focus on the own row"): the details button when the row has workspace lines, else
 * the row's name, never Leave my devices (one press of it only arms it).
 */
export function ownRowTarget(has: { details: boolean; name: boolean }): "details" | "name" | "" {
  if (has.details) {
    return "details";
  }
  return has.name ? "name" : "";
}
