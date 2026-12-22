// Start over with an empty cloud space and the old cloud space it leaves (`specs/yccg-cloud/
// ux-notes.md` 17.7, 17.8, criteria 32c and 32d): the `old` of `GET /api/account`, which control
// shows when, and what a return asks the page to do. The acts and their answers are
// `lib/freshActs.ts`, the steps of founding the new group `lib/founding.ts`. No words are here:
// every text is `curvyo-ui-core::start_over_text`'s through `lib/startOverText.ts`. Pure, so
// `tests/startOver.test.ts` covers it without a bundler.

import { type ActAlert, type ActReturn, alertOfReturn } from "./freshActs.ts";
import type { DeviceTab } from "./restoreSteps.ts";

/** What `GET /api/account` says of the account's old cloud space: no names, no room ids. */
export interface OldSpace {
  rooms: number;
  bytes: number;
  /** Unix seconds of the newest file in the old rooms; 0 when unknown. */
  lastWrite: number;
  backups: number;
  /** The room ids (32 hex) of the account's old device groups: the account's own, never shown. A
   * browser whose group is one of them still acts for the account (UX review b4b M1). */
  groups: string[];
}

const ROOM_HEX = /^[0-9a-f]{32}$/;
const whole = (n: unknown): n is number => typeof n === "number" && Number.isSafeInteger(n) && n >= 0;

/** The `old` of the cloud's answer: `null` none (an older cloud has no key), `undefined` for an
 * answer that is not the cloud's, a damaged `old` included (never a guess). */
export function readOldSpace(text: string): OldSpace | null | undefined {
  try {
    const parsed: unknown = JSON.parse(text);
    const body = parsed as Record<string, unknown> | null;
    if (body === null || typeof body !== "object") {
      return undefined;
    }
    const old = body.old;
    if (old === undefined || old === null) {
      return null;
    }
    const space = old as Record<string, unknown>;
    if (typeof old !== "object" || !whole(space.rooms) || !whole(space.bytes) || !whole(space.last_write) || !whole(space.backups)) {
      return undefined;
    }
    const groups = space.groups === undefined ? [] : space.groups;
    if (!Array.isArray(groups) || !groups.every((id) => typeof id === "string" && ROOM_HEX.test(id))) {
      return undefined;
    }
    return { rooms: space.rooms, bytes: space.bytes, lastWrite: space.last_write, backups: space.backups, groups: groups as string[] };
  } catch {
    return undefined;
  }
}

/** What the page knows when a return is dealt with. */
export interface ReturnFacts {
  signedIn: boolean;
  /** This browser holds a device group (a removed one is none). */
  holdsGroup: boolean;
  /** Whether this tab is the browser's device: no other tab founds (criterion 39). */
  deviceTab: DeviceTab;
  /** The account's current group room: `null` none, `undefined` unknown. */
  linkedGroup: string | null | undefined;
  /** The account's old cloud space as `GET /api/account` now says. */
  old: OldSpace | null | undefined;
}

/** What a return asks of the page: an alert, and whether it asks the cloud to confirm the act or
 * says that another tab is the device. */
export interface ReturnStep {
  alert: ActAlert | null;
  step: "ask" | "other-tab" | "none";
}

/** `done` never founds by itself: anyone can write that address. It asks the cloud whether this
 * session confirmed the act (`readConfirmed`), and only where a founding could follow: this tab is
 * the device, this browser holds no group, and the account has an old space and no current group
 * (another tab may have done it). In a tab that is not the device it says so instead. `deleted` while the account still names an old
 * space did not delete everything: the same sentence as `failed`. */
export function returnStep(back: ActReturn, facts: ReturnFacts): ReturnStep {
  const hasOld = facts.old !== null && facts.old !== undefined;
  if (back.act === "start-over" && back.outcome === "done") {
    const could = facts.signedIn && !facts.holdsGroup && facts.deviceTab !== "pending" && facts.linkedGroup === null && hasOld;
    return { alert: null, step: !could ? "none" : facts.deviceTab === "mine" ? "ask" : "other-tab" };
  }
  if (back.act === "delete-old" && back.outcome === "deleted") {
    return { alert: facts.signedIn && hasOld ? { kind: "failed" } : null, step: "none" };
  }
  return { alert: alertOfReturn(back, hasOld), step: "none" };
}

/** What decides which of the three controls shows. */
export interface ShownFacts {
  /** The desktop shows none of them (ux-notes 17.10). */
  desktop: boolean;
  /** Signed in with a browser session on a cloud with login. */
  signedIn: boolean;
  /** This browser is in a device group (a removed one is none). */
  inGroup: boolean;
  linkedGroup: string | null | undefined;
  old: OldSpace | null | undefined;
}

/** Start over: a browser in no group, the account with a current group (17.7). Not in state S, and
 * never where the account has nothing. */
export function startOverOffered(f: ShownFacts): boolean {
  return !f.desktop && f.signedIn && !f.inGroup && typeof f.linkedGroup === "string";
}

/** State S: the old space is set aside, the account has no current group, this browser holds none. */
export function stateS(f: ShownFacts): boolean {
  return !f.desktop && f.signedIn && !f.inGroup && f.linkedGroup === null && f.old !== null && f.old !== undefined;
}

/** The continuation button: state S, and after its own founding failed (the group it made is
 * attached but not yet the account's, so the button stays as the retry). */
export function continuationShown(f: ShownFacts, founded: boolean): boolean {
  if (f.desktop || !f.signedIn || f.old === null || f.old === undefined || f.linkedGroup !== null) {
    return false;
  }
  return founded || !f.inGroup;
}

/** The continuation row: `none`, the button, or `busy` ("Starting..."). The founding holds `busy`
 * from the press (or the `done` return) until the link is confirmed or the step failed, whatever
 * the group it made already shows: nothing else of the new group is on screen meanwhile (UX
 * review b4b M2). */
export type Continuation = "none" | "button" | "busy";

/** What the continuation row shows for `facts` while the founding `running` (or not) and after it
 * `founded` a group that failed. */
export function continuationState(f: ShownFacts, s: { running: boolean; founded: boolean }): Continuation {
  if (f.desktop || !f.signedIn) {
    return "none";
  }
  if (s.running) {
    return "busy";
  }
  return continuationShown(f, s.founded) ? "button" : "none";
}

/** The Old cloud space row: any browser of the account while the cloud names an old space. */
export function oldRowShown(f: Pick<ShownFacts, "desktop" | "signedIn" | "old">): boolean {
  return !f.desktop && f.signedIn && f.old !== null && f.old !== undefined;
}

/** Whether the account's Restore my devices row shows: the account has a current group, or an old
 * space alone (state S), for a browser in no group (ux-notes 17.1). */
export function accountHasSpace(linkedGroup: string | null | undefined, old: OldSpace | null | undefined): boolean {
  return typeof linkedGroup === "string" || (old !== null && old !== undefined);
}
