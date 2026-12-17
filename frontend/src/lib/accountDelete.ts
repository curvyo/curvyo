// Delete my account in the Account block (`specs/yccg-cloud/ux-notes.md` 15.6, criterion 36): the
// typed name, what the cloud's answers mean, the outcome of the fresh sign-in in the URL fragment
// (`#delete=<outcome>`) and which line each outcome leaves. No words are here: every text is
// `curvyo-ui-core::account_text`'s through `lib/accountText.ts`. Pure, so
// `tests/accountDelete.test.ts` covers it without a bundler.

import { noAnswer } from "./account.ts";

/** What a deletion's sign-in ended with, as the cloud's 303 names it. */
export type DeleteOutcome = "deleted" | "other-account" | "not-fresh" | "unreachable" | "throttled" | "incomplete" | "failed";

/** The outcome in the URL fragment of a return. `provider` is "" when the cloud did not know it. */
export interface DeleteReturn {
  outcome: DeleteOutcome;
  provider: string;
  wait: number;
}

const OUTCOMES: readonly string[] = ["deleted", "other-account", "not-fresh", "unreachable", "throttled", "incomplete", "failed"];
const PROVIDER_ID = /^[a-z0-9-]{1,32}$/;
const WAIT = /^[0-9]{1,6}$/;

/** The return a fragment (`#delete=...`) holds; `null` when the fragment is none of ours. A
 * damaged fragment of ours reads as `incomplete`, never as a guess (and never as `deleted`). */
export function readDeleteReturn(hash: string): DeleteReturn | null {
  const params = new URLSearchParams(hash.startsWith("#") ? hash.slice(1) : hash);
  const word = params.get("delete");
  if (word === null) {
    return null;
  }
  const given = params.get("provider") ?? "";
  const provider = PROVIDER_ID.test(given) ? given : "";
  if (!OUTCOMES.includes(word)) {
    return { outcome: "incomplete", provider, wait: 0 };
  }
  if (word === "throttled") {
    const wait = params.get("wait") ?? "";
    return WAIT.test(wait) ? { outcome: "throttled", provider, wait: Number(wait) } : { outcome: "incomplete", provider, wait: 0 };
  }
  return { outcome: word as DeleteOutcome, provider, wait: 0 };
}

/** The line or alert a deletion's return leaves in the Account block. `deleted` is a state line
 * above the provider buttons; every other outcome is an alert under Delete my account. */
export type DeleteAlert =
  | { kind: "otherAccount" }
  | { kind: "notFresh"; provider: string }
  | { kind: "unreachable"; provider: string }
  | { kind: "throttled"; wait: number }
  | { kind: "incomplete" }
  | { kind: "failed" }
  | { kind: "notConnected" };

/** The alert of a return; `deleted` has none. */
export function deleteAlertOfReturn(back: DeleteReturn): DeleteAlert | null {
  switch (back.outcome) {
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
    default:
      return { kind: "failed" };
  }
}

/** What the page shows after a return, given what `/api/me` says now: a `deleted` outcome while
 * the session is still there did not delete (the cookie was not cleared): the deletion failed. */
export function deleteReturnStep(back: DeleteReturn, signedIn: boolean): { deleted: boolean; alert: DeleteAlert | null } {
  if (back.outcome === "deleted") {
    return signedIn ? { deleted: false, alert: { kind: "failed" } } : { deleted: true, alert: null };
  }
  return { deleted: false, alert: deleteAlertOfReturn(back) };
}

/** The body of `POST /api/account/delete`: the typed display name. */
export function deleteBody(name: string): string {
  return JSON.stringify({ name });
}

/** The first sentence of a confirm's text, the group's accessible name: the whole text is the
 * paragraph inside, so a screen reader reads it once (UX review b4b minor 2). A full stop inside
 * a number ("1.2 GB") ends nothing: only punctuation followed by a space or the end does. */
export function firstSentence(text: string): string {
  const end = text.search(/[.?!](?=\s|$)/);
  return end < 0 ? text : text.slice(0, end + 1);
}

/** Whether the typed text names the account: equal after trimming spaces at both ends, exactly
 * otherwise (case, accents and look-alikes count). */
export function nameMatches(typed: string, name: string): boolean {
  return name.trim() !== "" && typed.trim() === name.trim();
}

/** The rooms and bytes `GET /api/account` says the account holds; `null` for an answer that is
 * not the cloud's. */
export interface AccountUsage {
  rooms: number;
  bytes: number;
}

export function readAccountUsage(text: string): AccountUsage | null {
  try {
    const parsed: unknown = JSON.parse(text);
    const body = parsed as Record<string, unknown> | null;
    if (body === null || typeof body !== "object") {
      return null;
    }
    const { rooms, bytes } = body;
    const whole = (n: unknown): n is number => typeof n === "number" && Number.isSafeInteger(n) && n >= 0;
    return whole(rooms) && whole(bytes) ? { rooms, bytes } : null;
  } catch {
    return null;
  }
}

/** What the cloud answered to the deletion's start. */
export type DeleteStart = { kind: "go"; location: string } | { kind: "signedOut" } | { kind: "alert"; alert: DeleteAlert };

/** Reads the answer of `POST /api/account/delete` for the account's `provider` name id (`status`
 * 0: no answer). The location is followed only when it is an `https` address or an `http` address
 * of a loopback host, as a sign-in's. */
export function readDeleteStart(provider: string, status: number, text: string): DeleteStart {
  if (noAnswer(status, text)) {
    return { kind: "alert", alert: { kind: "notConnected" } };
  }
  let body: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed !== null && typeof parsed === "object") {
      body = parsed as Record<string, unknown>;
    }
  } catch {
    // an answer that is no JSON is a failure below
  }
  if (status === 200 && typeof body.location === "string" && navigable(body.location)) {
    return { kind: "go", location: body.location };
  }
  if (status === 401) {
    return { kind: "signedOut" };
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

export function navigable(location: string): boolean {
  try {
    const url = new URL(location);
    return url.protocol === "https:" || (url.protocol === "http:" && ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname));
  } catch {
    return false;
  }
}

/** The step of the Sign in and delete press: the guard of the Inline confirm is counted from the
 * moment the field matched (typing is the first act, so the 400 ms start there). */
export const TYPED_GUARD_MS = 400;

/** The moment the action became enabled: `null` while the typed text does not match, the first
 * moment it did, kept while it keeps matching. */
export function enabledSince(before: number | null, matches: boolean, now: number): number | null {
  if (!matches) {
    return null;
  }
  return before ?? now;
}

/** Whether a press or Enter acts: the text matches and has done so for the guard's time. */
export function typedActAllowed(since: number | null, now: number): boolean {
  return since !== null && now - since >= TYPED_GUARD_MS;
}
