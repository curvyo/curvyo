// The desktop's Account block and the sessions list (`specs/yccg-cloud/ux-notes.md` 16): what the
// host's answers mean, which line each ending of a sign-in leaves, and how the account's sessions
// are read and ordered. No words are here (`curvyo-ui-core::account_app_text` and `account_text`
// through `lib/accountText.ts`), and no field of any host answer can hold the session bearer, the
// one-time code, the verifier or the app's state: the host never sends them. Pure, so
// `tests/accountApp.test.ts` covers it without a bundler.

import { type Alert, type Login, type Me, noAnswer, readLogin, readMe } from "./account.ts";

/** How often the page asks the host what a running sign-in is at (ms). */
export const POLL_MS = 500;

/** What `cloud_me` answers: no block, or the cloud with the text of its `/api/me`. */
export type CloudMeAnswer =
  | { kind: "none" }
  | { kind: "cloud"; login: string; shown: string; ended: boolean; me: string };

/** The cloud the block shows. */
export interface DesktopCloud {
  login: Login;
  /** The cloud's address as shown ("cloud.lan"). */
  shown: string;
  /** The session ended on the cloud's word and no sign-in followed. */
  ended: boolean;
  me: Me;
}

/** The block's cloud from the host's answer; `null` when no block shows. */
export function readCloudMe(answer: CloudMeAnswer): DesktopCloud | null {
  if (answer.kind !== "cloud") {
    return null;
  }
  const login = readLogin(JSON.stringify({ login: answer.login }));
  const me = readMe(answer.me);
  if ((login !== "optional" && login !== "required") || me === null) {
    return null;
  }
  return { login, shown: answer.shown, ended: answer.ended, me };
}

/** How a sign-in ended (`cloud_signin::Word`). */
export type Word = "ok" | "refused" | "unreachable" | "throttled" | "incomplete" | "notConnected" | "noKeyStore";

/** What the host says a sign-in is at. */
export type Progress =
  | { kind: "idle" }
  | { kind: "waiting"; address: string | null }
  | { kind: "done"; word: Word; provider: string; reference: string; wait: number };

/** The alert an ending leaves under its provider's button; `ok` leaves none. */
export function alertOfEnding(done: Extract<Progress, { kind: "done" }>): Alert | null {
  const { provider } = done;
  switch (done.word) {
    case "ok":
      return null;
    case "refused":
      return { kind: "refused", provider, ref: done.reference };
    case "unreachable":
      return { kind: "unreachable", provider };
    case "throttled":
      return { kind: "throttled", provider, wait: done.wait };
    case "notConnected":
      return { kind: "notConnected", provider };
    case "noKeyStore":
      return { kind: "noKeyStore", provider };
    default:
      return { kind: "incomplete", provider };
  }
}

/** How a host sign-out ended (`cloud_account::SignOut`) as the row's alert; `null` is done. */
export function readHostSignOut(word: string): Alert | null {
  if (word === "done") {
    return null;
  }
  return { kind: "signOutFailed", offline: word === "offline" };
}

/** What the host answers for a call of the cloud: its status (0: no answer) and body. */
export interface HostRaw {
  status: number;
  body: string;
}

/** A session row as the cloud lists it (no address, no device name: the cloud keeps none). */
export interface SessionRow {
  id: string;
  app: boolean;
  /** Unix seconds. */
  created: number;
  /** Unix seconds, rounded to the hour by the cloud. */
  lastUse: number;
  current: boolean;
}

const SESSION_ID = /^[0-9a-f]{16}$/;

/** The rows of `GET /api/sessions`; `null` when the answer is not the cloud's list. */
export function readSessions(status: number, text: string): SessionRow[] | null {
  if (status !== 200) {
    return null;
  }
  try {
    const parsed: unknown = JSON.parse(text);
    const list = (parsed as Record<string, unknown> | null)?.sessions;
    if (!Array.isArray(list)) {
      return null;
    }
    const rows: SessionRow[] = [];
    for (const entry of list as unknown[]) {
      const row = entry as Record<string, unknown> | null;
      const whole = (n: unknown): n is number => typeof n === "number" && Number.isSafeInteger(n) && n >= 0;
      if (
        row === null ||
        typeof row !== "object" ||
        typeof row.id !== "string" ||
        !SESSION_ID.test(row.id) ||
        (row.kind !== "browser" && row.kind !== "app") ||
        !whole(row.created) ||
        !whole(row.last_use) ||
        typeof row.current !== "boolean"
      ) {
        return null;
      }
      rows.push({ id: row.id, app: row.kind === "app", created: row.created, lastUse: row.last_use, current: row.current });
    }
    return rows;
  } catch {
    return null;
  }
}

/** The order of the list: this device first, then the latest use, then the latest sign-in. */
export function orderSessions(rows: readonly SessionRow[]): SessionRow[] {
  return [...rows].sort(
    (a, b) => Number(b.current) - Number(a.current) || b.lastUse - a.lastUse || b.created - a.created,
  );
}

/** The rows shown before "Show all". */
export const SESSIONS_SHOWN = 10;

/** What the cloud answered to a revoke: done (also for a session that had already ended), the
 * session of this very sign-in, a session that ended meanwhile, no answer, or a refusal. */
export type Revoked = { kind: "done"; current: boolean } | { kind: "signed-out" } | { kind: "offline" } | { kind: "failed" };

/** Reads the answer of `POST /api/sessions/revoke`. */
export function readRevoke(status: number, text: string): Revoked {
  if (status === 200) {
    try {
      const current = (JSON.parse(text) as Record<string, unknown> | null)?.current === true;
      return { kind: "done", current };
    } catch {
      return { kind: "failed" };
    }
  }
  if (status === 400) {
    // The id is none of this account's: it ended already, which is what was asked for.
    return { kind: "done", current: false };
  }
  if (status === 401) {
    return { kind: "signed-out" };
  }
  return noAnswer(status, text) ? { kind: "offline" } : { kind: "failed" };
}

/** The focus target that means the "Show all" button, not a row. */
export const SHOW_ALL_FOCUS = "\u0000show-all";

/** Where the focus goes after the row at `index` of `ids` left: the next row's button when it is
 * shown (`limit` rows are: the first ten until "Show all"), else "Show all" while rows stay folded,
 * else the previous row, else the disclosure row (`null`). */
export function focusAfterRevoke(ids: readonly string[], index: number, limit = ids.length): string | null {
  const next = ids[index + 1];
  if (next !== undefined && index + 1 < limit) {
    return next;
  }
  if (ids.length - 1 > limit) {
    return SHOW_ALL_FOCUS;
  }
  return ids[index - 1] ?? null;
}

/** The body of a revoke request. */
export function revokeBody(id: string): string {
  return JSON.stringify({ id });
}
