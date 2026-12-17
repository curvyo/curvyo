// Start over with an empty cloud space and the old cloud space it leaves (`specs/yccg-cloud/
// ux-notes.md` 17.7, 17.8, criteria 32c and 32d): the `old` of `GET /api/account`, the two acts'
// fragments and start answers, which control shows when, what a return asks the page to do, and the
// steps of founding the new group. No words are here: every text is
// `curvyo-ui-core::start_over_text`'s through `lib/startOverText.ts`. Pure, so
// `tests/startOver.test.ts` covers it without a bundler.

import { noAnswer } from "./account.ts";
import { navigable } from "./accountDelete.ts";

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

/** The two acts that need a typed name and a fresh sign-in. */
export type Act = "start-over" | "delete-old";

/** The path of each act's start. */
export const ACT_PATH: Record<Act, string> = {
  "start-over": "/api/account/start-over",
  "delete-old": "/api/account/delete-old",
};

const WORDS: Record<Act, readonly string[]> = {
  "start-over": ["done", "other-account", "not-fresh", "full", "failed", "unreachable", "incomplete", "throttled"],
  "delete-old": ["deleted", "other-account", "not-fresh", "failed", "unreachable", "incomplete", "throttled"],
};
const PROVIDER_ID = /^[a-z0-9-]{1,32}$/;
const WAIT = /^[0-9]{1,6}$/;

/** A return from the provider: the act, its outcome word, the provider id and the wait. */
export interface ActReturn {
  act: Act;
  outcome: string;
  provider: string;
  wait: number;
}

/** The return a fragment (`#start-over=...` or `#delete-old=...`) holds; `null` for none of ours.
 * A damaged fragment of ours reads as `failed`, whose sentence is true whatever happened. */
export function readActReturn(hash: string): ActReturn | null {
  const params = new URLSearchParams(hash.startsWith("#") ? hash.slice(1) : hash);
  const act: Act | null = params.has("start-over") ? "start-over" : params.has("delete-old") ? "delete-old" : null;
  if (act === null) {
    return null;
  }
  const word = params.get(act) ?? "";
  const given = params.get("provider") ?? "";
  const provider = PROVIDER_ID.test(given) ? given : "";
  if (!WORDS[act].includes(word)) {
    return { act, outcome: "failed", provider, wait: 0 };
  }
  if (word === "throttled") {
    const wait = params.get("wait") ?? "";
    return WAIT.test(wait) ? { act, outcome: word, provider, wait: Number(wait) } : { act, outcome: "failed", provider, wait: 0 };
  }
  return { act, outcome: word, provider, wait: 0 };
}

/** The line an act that changed nothing (or not all) leaves. */
export type ActAlert =
  | { kind: "otherAccount" }
  | { kind: "notFresh"; provider: string }
  | { kind: "unreachable"; provider: string }
  | { kind: "throttled"; wait: number }
  | { kind: "incomplete" }
  | { kind: "failed" }
  | { kind: "full"; hasOld: boolean }
  | { kind: "notConnected" };

/** The alert of a return; `done` and `deleted` have none here. */
export function alertOfReturn(back: ActReturn, hasOld: boolean): ActAlert | null {
  switch (back.outcome) {
    case "done":
    case "deleted":
      return null;
    case "other-account":
      return { kind: "otherAccount" };
    case "not-fresh":
      return { kind: "notFresh", provider: back.provider };
    case "unreachable":
      return { kind: "unreachable", provider: back.provider };
    case "throttled":
      return { kind: "throttled", wait: back.wait };
    case "incomplete":
      return { kind: "incomplete" };
    case "full":
      return { kind: "full", hasOld };
    default:
      return { kind: "failed" };
  }
}

/** What the page knows when a return is dealt with. */
export interface ReturnFacts {
  signedIn: boolean;
  /** This browser holds a device group (a removed one is none). */
  holdsGroup: boolean;
  /** The account's current group room: `null` none, `undefined` unknown. */
  linkedGroup: string | null | undefined;
  /** The account's old cloud space as `GET /api/account` now says. */
  old: OldSpace | null | undefined;
}

/** What a return asks of the page: an alert, and whether the continuation runs by itself. */
export interface ReturnStep {
  alert: ActAlert | null;
  found: boolean;
}

/** `done` founds the new group only if this browser still holds none and the account still has
 * no current group (another tab may have done it); `deleted` while the account still names an old
 * space did not delete everything: the same sentence as `failed`. */
export function returnStep(back: ActReturn, facts: ReturnFacts): ReturnStep {
  const hasOld = facts.old !== null && facts.old !== undefined;
  if (back.act === "start-over" && back.outcome === "done") {
    return { alert: null, found: facts.signedIn && !facts.holdsGroup && facts.linkedGroup === null };
  }
  if (back.act === "delete-old" && back.outcome === "deleted") {
    return { alert: facts.signedIn && hasOld ? { kind: "failed" } : null, found: false };
  }
  return { alert: alertOfReturn(back, hasOld), found: false };
}

/** What the cloud answered to an act's start. `none` and `signedOut` have no sentence of their own:
 * the page reads who is signed in and what the account holds again. */
export type ActStart =
  | { kind: "go"; location: string }
  | { kind: "signedOut" }
  | { kind: "none" }
  | { kind: "alert"; alert: ActAlert };

/** Reads the answer of an act's start (`status` 0: no answer). The location is followed only when
 * it is an `https` address or an `http` address of a loopback host, as a sign-in's. */
export function readActStart(provider: string, hasOld: boolean, status: number, text: string): ActStart {
  let body: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed !== null && typeof parsed === "object") {
      body = parsed as Record<string, unknown>;
    }
  } catch {
    // an answer that is no JSON is a failure below
  }
  // The cloud's own "busy" is an answer (the table's `failed`), not a proxy that answered for it.
  if (!(status === 503 && body.error === "busy") && noAnswer(status, text)) {
    return { kind: "alert", alert: { kind: "notConnected" } };
  }
  if (status === 200 && typeof body.location === "string" && navigable(body.location)) {
    return { kind: "go", location: body.location };
  }
  if (status === 401) {
    return { kind: "signedOut" };
  }
  if (status === 409 && body.error === "none") {
    return { kind: "none" };
  }
  if (status === 409 && body.error === "full") {
    return { kind: "alert", alert: { kind: "full", hasOld } };
  }
  if (status === 429 && body.outcome === "throttled") {
    const wait = typeof body.wait === "number" && Number.isFinite(body.wait) && body.wait >= 0 ? body.wait : 60;
    return { kind: "alert", alert: { kind: "throttled", wait } };
  }
  if (status === 503 && body.outcome === "unreachable") {
    return { kind: "alert", alert: { kind: "unreachable", provider } };
  }
  return { kind: "alert", alert: { kind: "failed" } };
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

/** How long the founding waits for the account's own answer to name the new group (ms). */
export const LINK_READ_MS = 5_000;

/** The founding is over when the link is confirmed and the account's answer names a group: only
 * then the button could not flash back (it shows while `linked_group` is `null`). */
export function foundingLinked(linkedGroup: string | null | undefined, elapsedMs: number): boolean {
  return typeof linkedGroup === "string" || elapsedMs >= LINK_READ_MS;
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

/** Why the new group could not be started. */
export type NotStarted = "not-connected" | "timeout" | "store" | "keys";

/** How long the founding may wait for the group's first connection, and the link's answer (ms). */
export const FOUND_MS = 30_000;

/** What one look at the founding group says to do. */
export function foundStep(f: { online: boolean; refused: boolean; elapsedMs: number }): "wait" | "online" | "fail" {
  if (f.online) {
    return "online";
  }
  return f.refused || f.elapsedMs >= FOUND_MS ? "fail" : "wait";
}

/** The reason of a founding that ended without an answer: the cloud refused the group or the
 * session ended (`store`), no connection (`not-connected`), or no answer in time (`timeout`). A
 * failed local write is `keys`, the browser's own failure, not the cloud's. */
export function foundReason(f: { refused: boolean; reach: string }): NotStarted {
  if (f.refused) {
    return "store";
  }
  return f.reach === "unreachable" ? "not-connected" : "timeout";
}

/** What the link's answer after the founding means: only `done` is the new group's account link. */
export function linkedByFounding(word: string): boolean {
  return word === "done";
}

/** What founding the browser's new group ended with: its first connection is up and its keys are
 * stored (`started`), this browser holds a group already, or why it could not start. */
export type FoundResult = { kind: "started" } | { kind: "has-group" } | { kind: "failed"; reason: NotStarted };

/** The result of a founding whose first connection is up: `started` only when the group's keys and
 * files are stored here (a failed write sends no `Link`, so the account never names a group this
 * browser cannot open after a reload). */
export function foundResult(stored: boolean): FoundResult {
  return stored ? { kind: "started" } : { kind: "failed", reason: "keys" };
}

/** Whether a retry waits again for the group an earlier founding made: it is still attached and the
 * cloud did not refuse it. A refused genesis made no room, so that group is dropped and founded anew. */
export function reuseFounded(f: { kept: boolean; attached: boolean; refused: boolean }): boolean {
  return f.kept && f.attached && !f.refused;
}

/** How the founding of the new group ended, for the focus: it held a group already, its step
 * failed, the link answered with `word`, or the link did not answer in time. */
export type FoundingEnd =
  | { kind: "has-group" }
  | { kind: "failed" }
  | { kind: "linked"; word: string }
  | { kind: "no-answer" };

/** What takes the focus once the hold ends: a failed step the retry button; a confirmed link Make a
 * recovery code (the first thing to do in the new group); a lost founding (`linked-account`) Leave
 * my devices; any other answer the Link row, which shows its refusal; nothing else. One choice per end, so no later assignment can override an earlier one
 * (UX review b4b third pass, M1). */
export function focusAfterFounding(end: FoundingEnd): string {
  switch (end.kind) {
    case "failed":
      return "[data-start-empty]";
    case "linked":
      if (linkedByFounding(end.word)) {
        return "[data-recovery-open]";
      }
      // Lost to another browser: no Link row button; Leave my devices is the way on (UX review
      // b4b pass 4, minor 1).
      return end.word === "linked-account" ? "[data-leave-own]" : "[data-account-link]";
    default:
      return "";
  }
}
