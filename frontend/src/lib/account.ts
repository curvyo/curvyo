// The Account block's rules in the Share tab (`specs/yccg-cloud/ux-notes.md` 14): what the cloud's
// answers mean, how a sign-in's outcome in the URL fragment is read, which outcome stands under
// which button and when the block shows at all. No words are here: every text comes from
// `curvyo-ui-core::account_text` through `lib/accountText.ts`. Pure, so `tests/account.test.ts`
// covers it without a bundler.

/** The cloud's `login` as `/.well-known/curvyo-cloud` states it; `required` is slice b2's. */
export type Login = "off" | "optional" | "required";

/** The most the page waits for `/api/me` before the block stays away (ux-notes 14.1). */
export const ME_TIMEOUT_MS = 5000;
/** The per-browser flag that tells a page it was signed in (ux-notes 14.3); no name is in it. */
export const SIGNED_IN_FLAG = "curvyo.cloud-signed-in";
/** The provider id the session that ended was made with, for Sign in again (ux-notes 15.5); an
 * id, never a name, and no token. */
export const PROVIDER_FLAG = "curvyo.cloud-signed-in-provider";
/** The paths of the cloud's account routes (ADR k68q note 2026-12-14). */
export const ME_PATH = "/api/me";
export const START_PATH = "/api/oidc/start";
export const SIGN_OUT_PATH = "/api/signout";
export const SIGN_OUT_EVERYWHERE_PATH = "/api/signout-everywhere";

/** What `/.well-known/curvyo-cloud` says about login; `null` when it is no such document. */
export function readLogin(text: string): Login | null {
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed === null || typeof parsed !== "object") {
      return null;
    }
    const login = (parsed as Record<string, unknown>).login;
    return login === "optional" || login === "required" ? login : "off";
  } catch {
    return null;
  }
}

/** A provider as the cloud lists it, in the order of its config file. */
export interface Provider {
  id: string;
  name: string;
}

/** `/api/me`: signed out with the providers, or signed in with the one fact the block shows. */
export type Me =
  | { signedIn: false; providers: Provider[] }
  | { signedIn: true; name: string; providerId: string; provider: string; admin: boolean };

/** The answer of `/api/me`, or `null` when it is not the cloud's (a damaged or foreign body). */
export function readMe(text: string): Me | null {
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed === null || typeof parsed !== "object") {
      return null;
    }
    const me = parsed as Record<string, unknown>;
    if (me.signed_in === true) {
      if (typeof me.display_name !== "string" || typeof me.provider_id !== "string" || typeof me.provider !== "string") {
        return null;
      }
      return {
        signedIn: true,
        name: me.display_name,
        providerId: me.provider_id,
        provider: me.provider,
        // The cloud says `active`, `renew` or `none` since b2; a `true` is the b1 answer. An admin
        // whose rights ended (`renew`) is still the cloud's admin.
        admin: me.admin === true || me.admin === "active" || me.admin === "renew",
      };
    }
    if (me.signed_in === false && Array.isArray(me.providers)) {
      const providers: Provider[] = [];
      for (const entry of me.providers as unknown[]) {
        const row = entry as Record<string, unknown> | null;
        if (row === null || typeof row !== "object" || typeof row.id !== "string" || typeof row.name !== "string") {
          return null;
        }
        providers.push({ id: row.id, name: row.name });
      }
      return { signedIn: false, providers };
    }
    return null;
  } catch {
    return null;
  }
}

/** Whether the block shows: the cloud offers login, and `/api/me` answered (a page that was not
 * answered shows nothing rather than buttons it cannot name). */
export function blockShown(login: Login | null, me: Me | null): boolean {
  return (login === "optional" || login === "required") && me !== null;
}

/** What a sign-in ended with, as the cloud's 303 names it. */
export type Outcome = "ok" | "refused" | "unreachable" | "throttled" | "incomplete";

/** The outcome in the URL fragment of a return (ux-notes 14.10 item 2). `provider` is "" when the
 * cloud did not know it (no transaction found, a blocked address). */
export interface Return {
  outcome: Outcome;
  provider: string;
  ref: string;
  wait: number;
}

const OUTCOMES: readonly string[] = ["ok", "refused", "unreachable", "throttled", "incomplete"];
const PROVIDER_ID = /^[a-z0-9-]{1,32}$/;
const REFERENCE = /^[0-9A-Z]{4}$/;
const WAIT = /^[0-9]{1,6}$/;

/** The return a fragment (`#signin=...`) holds; `null` when the fragment is none of ours. A
 * fragment of ours that is damaged reads as `incomplete`, never as a guess. */
export function readReturn(hash: string): Return | null {
  const params = new URLSearchParams(hash.startsWith("#") ? hash.slice(1) : hash);
  const word = params.get("signin");
  if (word === null) {
    return null;
  }
  const provider = params.get("provider") ?? "";
  const known = PROVIDER_ID.test(provider) ? provider : "";
  const damaged: Return = { outcome: "incomplete", provider: known, ref: "", wait: 0 };
  if (!OUTCOMES.includes(word)) {
    return damaged;
  }
  const ref = params.get("ref") ?? "";
  const wait = params.get("wait") ?? "";
  if (word === "refused") {
    return REFERENCE.test(ref) ? { outcome: "refused", provider: known, ref, wait: 0 } : damaged;
  }
  if (word === "throttled") {
    return WAIT.test(wait) ? { outcome: "throttled", provider: known, ref: "", wait: Number(wait) } : damaged;
  }
  return { outcome: word as Outcome, provider: known, ref: "", wait: 0 };
}

/** The address without its fragment (the path and query), for `history.replaceState`. */
export function withoutFragment(location: { pathname: string; search: string }): string {
  return `${location.pathname}${location.search}`;
}

/** An outcome that stands under a provider's button, or under the Sign out row. */
export type Alert =
  | { kind: "refused"; provider: string; ref: string }
  | { kind: "unreachable"; provider: string }
  | { kind: "throttled"; provider: string; wait: number }
  | { kind: "incomplete"; provider: string }
  | { kind: "notConnected"; provider: string }
  /** The desktop has no system key store to keep a sign-in (ux-notes 16.9 item 3). */
  | { kind: "noKeyStore"; provider: string }
  /** The Sign out row's own failure: no answer ("Not connected...") or any other failure. */
  | { kind: "signOutFailed"; offline: boolean };

/** The alert of a return; `ok` has none. */
export function alertOfReturn(back: Return): Alert | null {
  switch (back.outcome) {
    case "ok":
      return null;
    case "refused":
      return { kind: "refused", provider: back.provider, ref: back.ref };
    case "unreachable":
      return { kind: "unreachable", provider: back.provider };
    case "throttled":
      return { kind: "throttled", provider: back.provider, wait: back.wait };
    default:
      return { kind: "incomplete", provider: back.provider };
  }
}

/** A sign-in that returned `ok` while `/api/me` says nobody is signed in (the cookie did not
 * come along, cookies blocked): it did not complete. */
export function returnCheck(back: Return, me: Me): Alert | null {
  if (back.outcome === "ok") {
    return me.signedIn ? null : { kind: "incomplete", provider: back.provider };
  }
  return alertOfReturn(back);
}

/** The provider whose button an alert stands under: the one it names, else the last button
 * (ux-notes 14.3: an outcome without a provider). `null` for an alert of the Sign out row. */
export function alertHome(alert: Alert, providers: readonly Provider[]): string | null {
  if (alert.kind === "signOutFailed") {
    return null;
  }
  if (providers.some((p) => p.id === alert.provider)) {
    return alert.provider;
  }
  return providers[providers.length - 1]?.id ?? null;
}

/** The text of a failed sign-out on the row: no answer is "not connected", else "could not". */
export function signOutAlert(connected: boolean): Alert {
  return { kind: "signOutFailed", offline: !connected };
}

/** Whether an answer is no answer of the cloud: nothing came (`status` 0), or the proxy in front of
 * it answered for it (502, 504, and a 503 without the cloud's own JSON body, which names an
 * `outcome`). Such an answer reads as "Not connected", never as a sign-in outcome. */
export function noAnswer(status: number, text: string): boolean {
  if (status === 0 || status === 502 || status === 504) {
    return true;
  }
  if (status !== 503) {
    return false;
  }
  try {
    const parsed: unknown = JSON.parse(text);
    return parsed === null || typeof parsed !== "object" || typeof (parsed as Record<string, unknown>).outcome !== "string";
  } catch {
    return true;
  }
}

/** What the cloud answered to a sign-in start. */
export type StartAnswer = { kind: "go"; location: string } | { kind: "alert"; alert: Alert };

/** Reads the answer of `POST /api/oidc/start` for `provider` (`status` 0: no answer; see `noAnswer`). The
 * location is followed only when it is an `https` address or an `http` address of a loopback host (R-SYS-015 is the cloud's
 * check; the page never navigates to another scheme). */
export function readStart(provider: string, status: number, text: string): StartAnswer {
  if (noAnswer(status, text)) {
    return { kind: "alert", alert: { kind: "notConnected", provider } };
  }
  let body: Record<string, unknown> = {};
  try {
    const parsed: unknown = JSON.parse(text);
    if (parsed !== null && typeof parsed === "object") {
      body = parsed as Record<string, unknown>;
    }
  } catch {
    // an answer that is no JSON is "did not complete" below
  }
  if (status === 200 && typeof body.location === "string" && navigable(body.location)) {
    return { kind: "go", location: body.location };
  }
  if (status === 429 && body.outcome === "throttled") {
    const wait = typeof body.wait === "number" && Number.isFinite(body.wait) && body.wait >= 0 ? body.wait : 60;
    return { kind: "alert", alert: { kind: "throttled", provider, wait } };
  }
  if (status === 503 && body.outcome === "unreachable") {
    return { kind: "alert", alert: { kind: "unreachable", provider } };
  }
  return { kind: "alert", alert: { kind: "incomplete", provider } };
}

function navigable(location: string): boolean {
  try {
    const url = new URL(location);
    if (url.protocol === "https:") {
      return true;
    }
    // The server's rule: http only to a loopback host (a test provider on this computer).
    return url.protocol === "http:" && ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname);
  } catch {
    return false;
  }
}

/** What a sign-out ended with (`status` 0: no answer; see `noAnswer`): done, or the alert of the row. */
export function readSignOut(status: number, text = ""): Alert | null {
  if (status === 200) {
    return null;
  }
  return signOutAlert(!noAnswer(status, text));
}

/** Whether the "Your sign-in has ended." line shows: the page was signed in (the flag) and is
 * not now. */
export function endedShown(flag: boolean, me: Me): boolean {
  return flag && !me.signedIn;
}

/** The flag after an answer of `/api/me`: set while signed in, kept while signed out (the line
 * stays until the next sign-in or Sign out here). */
export function flagAfterMe(flag: boolean, me: Me): boolean {
  return me.signedIn ? true : flag;
}

/** The storage the flag lives in (a `Storage` or a stand-in). */
export interface FlagStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

/** Reads the flag; storage that is missing or throws means no flag. */
export function readFlag(storage: () => FlagStorage): boolean {
  try {
    return storage().getItem(SIGNED_IN_FLAG) === "1";
  } catch {
    return false;
  }
}

/** Writes or clears the flag; storage that throws changes nothing. */
export function writeFlag(storage: () => FlagStorage, on: boolean): void {
  try {
    if (on) {
      storage().setItem(SIGNED_IN_FLAG, "1");
    } else {
      storage().removeItem(SIGNED_IN_FLAG);
    }
  } catch {
    // without storage the "ended" line never shows
  }
}

/** The provider id kept for Sign in again; `""` when none is kept or storage fails. A kept id is
 * used only when the cloud still lists that provider. */
export function readProviderFlag(storage: () => FlagStorage): string {
  try {
    const kept = storage().getItem(PROVIDER_FLAG) ?? "";
    return PROVIDER_ID.test(kept) ? kept : "";
  } catch {
    return "";
  }
}

/** Keeps the provider id of a signed-in session. Storage that throws changes nothing. */
export function writeProviderFlag(storage: () => FlagStorage, provider: string): void {
  try {
    if (PROVIDER_ID.test(provider)) {
      storage().setItem(PROVIDER_FLAG, provider);
    }
  } catch {
    // without storage Sign in again moves the focus to the Account block
  }
}

/** What Sign in again does: sign in with the provider of the ended session when the cloud still
 * lists it, else move the focus to the Account heading (ux-notes 15.5, CLOUD-SIGNIN-AGAIN-PROVIDER). */
export function signInAgainStep(kept: string, providers: readonly Provider[]): { act: "sign-in"; provider: string } | { act: "heading" } {
  return kept !== "" && providers.some((p) => p.id === kept) ? { act: "sign-in", provider: kept } : { act: "heading" };
}

/** The body of the JSON `POST`s: the CSRF rule wants `application/json` (ADR k68q decision 7). */
export function startBody(provider: string): string {
  return JSON.stringify({ provider });
}

/** How long a hidden announcement stays in the live region before it is emptied again, so that a
 * message that was said is never read to a person who comes to the region later (ux-notes 14.3). */
export const STATUS_MS = 6000;

/** The announcement after an answer of `/api/me`: it is dropped when the person turns out to be
 * signed in or out in a way the announcement does not know (the session ended or began elsewhere),
 * so it never says "Signed in as ..." about a session that is over. `before` is `null` for the
 * page's first answer. */
export function statusAfterMe(status: string, before: Me | null, after: Me): string {
  return before !== null && before.signedIn !== after.signedIn ? "" : status;
}

/** What the page still wants to focus: the Account heading (after a return) and a provider button
 * (`""` the first, else the provider's id: after a sign-out, or a cancelled unsaved-changes check). */
export interface FocusWish {
  heading: boolean;
  button: string | null;
}

export const NO_WISH: FocusWish = { heading: false, button: null };

/** One step of focus handling: which wish can be met now (`found`: what is on the page), and the
 * wishes that remain. A wish that cannot be met yet stays; one that was met is used up, so a tab
 * that mounts later never takes the focus again. The heading goes first. */
export function focusStep(
  wish: FocusWish,
  found: { heading: boolean; button: boolean },
): { act: "heading" | "button" | null; wish: FocusWish } {
  if (wish.heading && found.heading) {
    return { act: "heading", wish: { ...wish, heading: false } };
  }
  if (wish.button !== null && found.button) {
    return { act: "button", wish: { ...wish, button: null } };
  }
  return { act: null, wish };
}

/** The selector of the button a wish names; an id that is no provider id means the first one. */
export function buttonSelector(provider: string): string {
  return PROVIDER_ID.test(provider) ? `[data-account-provider="${provider}"]` : "[data-account-first]";
}
