// The acts that need a fresh sign-in at the provider (`specs/yccg-cloud/ux-notes.md` 17.7, 17.8, 19,
// criteria 32d and 133): their start paths, the fragment each one returns with, the cloud's answers
// to a start and to the question whether an act was confirmed, and the line each outcome leaves. No
// words are here: they are `lib/startOverText.ts`'s and `lib/startHereText.ts`'s. Pure, so
// `tests/startOver.test.ts` and `tests/startHere.test.ts` cover it without a bundler.

import { noAnswer } from "./account.ts";
import { navigable } from "./accountDelete.ts";

/** The acts that need a fresh sign-in: Start over and Delete old cloud space (with a typed name),
 * and Start in this browser. */
export type Act = "start-over" | "delete-old" | "found";

/** The path of each act's start. */
export const ACT_PATH: Record<Act, string> = {
  "start-over": "/api/account/start-over",
  "delete-old": "/api/account/delete-old",
  found: "/api/account/found",
};

const WORDS: Record<Act, readonly string[]> = {
  "start-over": ["done", "other-account", "not-fresh", "full", "failed", "unreachable", "incomplete", "throttled"],
  "delete-old": ["deleted", "other-account", "not-fresh", "failed", "unreachable", "incomplete", "throttled"],
  found: ["done", "other-account", "not-fresh", "linked", "full", "failed", "unreachable", "incomplete", "throttled"],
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

/** The return a fragment (`#start-over=...`, `#delete-old=...` or `#found=...`) holds; `null` for none of ours.
 * A damaged fragment of ours reads as `failed`, whose sentence is true whatever happened. */
export function readActReturn(hash: string): ActReturn | null {
  const params = new URLSearchParams(hash.startsWith("#") ? hash.slice(1) : hash);
  const act = (["start-over", "delete-old", "found"] as const).find((name) => params.has(name));
  if (act === undefined) {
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

/** The alert of a return; `done`, `deleted` and `linked` have none here. */
export function alertOfReturn(back: ActReturn, hasOld: boolean): ActAlert | null {
  switch (back.outcome) {
    case "done":
    case "deleted":
    case "linked":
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

/** What the cloud answered to an act's start. `none`, `linked` and `signedOut` have no sentence of
 * their own: the page reads who is signed in and what the account holds again. */
export type ActStart =
  | { kind: "go"; location: string }
  | { kind: "signedOut" }
  | { kind: "none" }
  | { kind: "linked" }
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
  if (status === 409 && body.error === "linked") {
    return { kind: "linked" };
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

/** The acts whose `done` a page may found a group on, once the cloud confirmed it. */
export type FoundingAct = Exclude<Act, "delete-old">;

/** Where the page asks whether this session's own fresh sign-in confirmed an act. */
export const CONFIRMED_PATH = "/api/account/confirmed";

/** The body of that question. */
export function confirmedBody(act: FoundingAct): string {
  return JSON.stringify({ act });
}

/** What the cloud said: `confirmed` once, `none` (a link, a reload, too late, another account),
 * the session is over, no answer of the cloud (ask again), or anything else. Only `confirmed`
 * founds a group: an address alone never does (criterion 133 c). */
export type Confirmed = "confirmed" | "none" | "signedOut" | "notConnected" | "failed";

/** Reads the answer of `CONFIRMED_PATH` (`status` 0: no answer). */
export function readConfirmed(status: number, text: string): Confirmed {
  if (status === 0 || status === 502 || status === 503 || status === 504) {
    return "notConnected";
  }
  if (status === 401) {
    return "signedOut";
  }
  if (status === 409) {
    return "none";
  }
  try {
    const body = JSON.parse(text) as { ok?: unknown } | null;
    return status === 200 && body?.ok === true ? "confirmed" : "failed";
  } catch {
    return "failed";
  }
}

/** What the cloud's word on a `done` leads to (19.5): `found` founds the group; `incomplete` is
 * Start in this browser's line; `quiet` says nothing, since after Start over the old space may be
 * set aside; `retry` is "not connected" with the button as the retry. */
export type AfterConfirmed = "found" | "incomplete" | "quiet" | "signed-out" | "retry" | "failed";

export function afterConfirmed(act: FoundingAct, answer: Confirmed): AfterConfirmed {
  switch (answer) {
    case "confirmed":
      return "found";
    case "none":
      return act === "found" ? "incomplete" : "quiet";
    case "signedOut":
      return "signed-out";
    case "notConnected":
      return "retry";
    default:
      return "failed";
  }
}
