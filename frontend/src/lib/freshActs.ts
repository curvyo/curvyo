// The acts that need a fresh sign-in at the provider (`specs/yccg-cloud/ux-notes.md` 17.7, 17.8,
// criterion 32d): their start paths, the fragment each one returns with, the cloud's answers to a
// start and the line each outcome leaves. No words are here: every text is `lib/startOverText.ts`'s.
// Pure, so `tests/startOver.test.ts` covers it without a bundler.

import { noAnswer } from "./account.ts";
import { navigable } from "./accountDelete.ts";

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
