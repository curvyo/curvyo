// Start in this browser (`specs/yccg-cloud/ux-notes.md` 19, criterion 133): which one control the
// Account block's slot holds, what an open confirm does when the account changes, what a return
// and the cloud's word on it lead to, and what the button does after a founding that failed. No
// words are here: they are `lib/startHereText.ts`'s. Pure, so `tests/startHere.test.ts` covers it
// without a bundler.

import type { Me } from "./account.ts";
import { type ActAlert, type ActReturn, alertOfReturn } from "./freshActs.ts";
import { type Person, samePerson, stillPerson } from "./person.ts";
import type { DeviceTab } from "./restoreSteps.ts";
import type { OldSpace } from "./startOver.ts";

/** What decides the slot. */
export interface SlotFacts {
  desktop: boolean;
  /** Signed in with a browser session on a cloud with login. */
  signedIn: boolean;
  /** This browser holds a device group (a removed one is none; a held workspace does not count). */
  inGroup: boolean;
  /** It is known whether it does: the saved group was read. */
  groupKnown: boolean;
  /** The account's current group: `null` none, `undefined` while it has not answered. */
  linkedGroup: string | null | undefined;
  old: OldSpace | null | undefined;
  deviceTab: DeviceTab;
  /** A restore or a Join runs in this tab. */
  restoring: boolean;
}

/** The one control of the slot (19.1): nothing, Start in this browser, the same greyed because
 * another tab is the device, Start with an empty cloud space (state S) or Restore my devices. */
export type Slot = "none" | "start-here" | "other-tab" | "start-empty" | "restore";

/** Which control the slot holds. While a line with a retry stands (`retry`), Start in this browser
 * stays through an answer that could not be read, until one names a group or an old space. */
export function slotOf(f: SlotFacts, retry = false): Slot {
  if (f.desktop || !f.signedIn || f.inGroup || f.restoring) {
    return "none";
  }
  if (typeof f.linkedGroup === "string") {
    return f.groupKnown ? "restore" : "none";
  }
  if (f.old !== null && f.old !== undefined) {
    return f.groupKnown && f.linkedGroup === null ? "start-empty" : "none";
  }
  const read = f.groupKnown && f.linkedGroup === null && f.old === null;
  if (!read && !retry) {
    return "none";
  }
  return f.deviceTab === "other" ? "other-tab" : f.deviceTab === "mine" ? "start-here" : "none";
}

/** Whether Start in this browser is offered, greyed or not. */
export function startHereOffered(slot: Slot): boolean {
  return slot === "start-here" || slot === "other-tab";
}

/** What an open confirm does with the account's latest answer: only one that names a group or an
 * old space closes it with a new control in its place; an unread answer does not (19.1). */
export function openConfirmStep(f: Omit<SlotFacts, "groupKnown" | "restoring" | "deviceTab">): "stay" | "linked" | "empty" | "close" {
  if (f.desktop || !f.signedIn || f.inGroup) {
    return "close";
  }
  if (typeof f.linkedGroup === "string") {
    return "linked";
  }
  return f.old !== null && f.old !== undefined ? "empty" : "stay";
}

/** What a return of the act asks of the page: to ask the cloud whether it confirms the act, to say
 * that another tab is the device (the button then asks the cloud), to show that the account has a
 * group by now, to show Start with an empty cloud space, a line, or nothing. */
export type HereReturn = { do: "ask" } | { do: "other-tab" } | { do: "linked" } | { do: "empty" } | { do: "alert"; alert: ActAlert } | { do: "none" };

/** Deals with `#found=<outcome>`. `done` never founds by itself: anyone can write that address. */
export function hereReturn(back: ActReturn, f: Omit<SlotFacts, "groupKnown" | "restoring">): HereReturn {
  if (f.desktop || !f.signedIn) {
    return { do: "none" };
  }
  if (back.outcome !== "done" && back.outcome !== "linked") {
    return { do: "alert", alert: alertOfReturn(back, false) ?? { kind: "failed" } };
  }
  // In a group: another tab did it, no line.
  if (f.inGroup) {
    return { do: "none" };
  }
  if (typeof f.linkedGroup === "string") {
    return { do: "linked" };
  }
  if (f.old !== null && f.old !== undefined) {
    return { do: "empty" };
  }
  if (back.outcome === "linked") {
    return { do: "alert", alert: { kind: "failed" } };
  }
  if (f.linkedGroup !== null || f.old !== null || f.deviceTab === "pending") {
    return { do: "none" };
  }
  return { do: f.deviceTab === "mine" ? "ask" : "other-tab" };
}

/** How long after the cloud's confirmation a retry founds without a new sign-in (criterion 133 b). */
export const CONFIRMED_MS = 300_000;

/** What the page may still do without a new confirm, for the person `who` alone: ask the cloud
 * again, or found because it confirmed at `at` (this page's clock, ms). */
export type Retry = { kind: "none" } | { kind: "ask"; who: Person } | { kind: "confirmed"; at: number; who: Person };

/** What a press of Start in this browser does for the person signed in: open the confirm, ask the
 * cloud again, or found. A clock set back opens the confirm. */
export function pressStep(retry: Retry, now: number, me: Person | null): "confirm" | "ask" | "found" {
  if (retry.kind === "none" || !samePerson(retry.who, me)) {
    return "confirm";
  }
  if (retry.kind === "ask") {
    return "ask";
  }
  return now >= retry.at && now - retry.at < CONFIRMED_MS ? "found" : "confirm";
}

/** Whether the retry stands after the page read who is signed in: not once that is nobody or another
 * person; `null` (no answer) says nothing. */
export function keepRetry(retry: Retry, me: Me | null): boolean {
  return retry.kind === "none" || stillPerson(retry.who, me);
}

/** What a retry without a confirm does with the cloud's answer to who is signed in now: found for the
 * same person, nothing for another or none, "not connected" without an answer. */
export function retryStep(who: Person, me: Me | null): "found" | "other" | "retry" {
  if (me === null) {
    return "retry";
  }
  return stillPerson(who, me) ? "found" : "other";
}

/** The control the greyed New workspace and Add device name as the one to press first (19.1), `""`
 * for none: Start in this browser while it is offered, Restore my devices while the slot shows it
 * (beside Start with an empty cloud space too). */
export function firstOf(slot: Slot): "start-here" | "restore" | "" {
  if (startHereOffered(slot)) {
    return "start-here";
  }
  return slot === "restore" || slot === "start-empty" ? "restore" : "";
}

/** Why New workspace and Add device are greyed in a browser without a group (19.1): while the slot
 * has a control to press `first` they name it, otherwise today's words (criterion 44 a). */
export function noGroupReason(named: boolean, first: string, cannotStart: string): string {
  return named ? first : cannotStart;
}
