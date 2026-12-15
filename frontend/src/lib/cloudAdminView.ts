// The rules of the cloud admin view at `/#admin` (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10,
// 15.13): when the page is an admin page at all, what a finished call does to it, the accounts
// list (order, filter, window), the room table's cap, the Allow cell, the fields' parsing and
// the focus each act leaves. No words are here (`lib/cloudAdminText.ts` names the keys). Pure,
// so `tests/cloudAdminView.test.ts` covers it without a bundler.

import type { FlagStorage } from "./account.ts";
import type { Account, AdminResult, AdminWindow, Refused, Room } from "./cloudAdmin.ts";

/** The per-tab flag that tells the page after a sign-in that it was an admin page (ux-notes
 * 15.7: the app's own intent, no server field). */
export const ADMIN_INTENT = "curvyo.cloud-admin";
/** The fragment of the admin view. */
export const ADMIN_FRAGMENT = "#admin";

/** Whether this tab kept the admin intent (it left for a sign-in from the admin page); storage
 * that is missing or throws means none. */
export function readIntent(storage: () => FlagStorage): boolean {
  try {
    return storage().getItem(ADMIN_INTENT) === "admin";
  } catch {
    return false;
  }
}

/** Keeps or drops the intent; storage that throws changes nothing. */
export function writeIntent(storage: () => FlagStorage, on: boolean): void {
  try {
    if (on) {
      storage().setItem(ADMIN_INTENT, "admin");
    } else {
      storage().removeItem(ADMIN_INTENT);
    }
  } catch {
    // without storage the return of the sign-in opens the editor, and Open cloud admin opens the view again
  }
}

/** Whether the page is a candidate for the admin view: the fragment says so, or it is the return
 * of the sign-in an admin page started (`signin=...` with the intent kept). Anything else is the
 * editor and never asks the cloud for admin rights. */
export function isAdminEntry(hash: string, intent: boolean): boolean {
  return hash === ADMIN_FRAGMENT || (intent && hash.startsWith("#signin="));
}

/** What the page becomes once `/api/me` says what the admin window is. */
export type Page = "view" | "fresh" | "editor";

export function pageAfterMe(window: AdminWindow): Page {
  return window === "active" ? "view" : window === "renew" ? "fresh" : "editor";
}

/** The admin page's state: the view, or the sign-in only (`ended`: it says why). */
export interface AdminPage {
  phase: "view" | "fresh";
  ended: boolean;
}

export const VIEW: AdminPage = { phase: "view", ended: false };

/** The page after a call: an `ended` answer (the cloud answered 404) turns it into the fresh
 * sign-in with "Your admin rights ended."; every other answer leaves it as it is. */
export function pageAfterCall(page: AdminPage, result: AdminResult<unknown>): AdminPage {
  return result.kind === "ended" ? { phase: "fresh", ended: true } : page;
}

/** Newest sign-in first; the name, then the id, keeps equal days in one order. */
export function sortAccounts(accounts: readonly Account[]): Account[] {
  return [...accounts].sort(
    (a, b) => b.lastSignIn.localeCompare(a.lastSignIn) || a.name.localeCompare(b.name) || a.id.localeCompare(b.id),
  );
}

/** The accounts whose display name holds `query`, case-insensitively, as typed. */
export function filterAccounts(accounts: readonly Account[], query: string): Account[] {
  const wanted = query.toLowerCase();
  return wanted === "" ? [...accounts] : accounts.filter((a) => a.name.toLowerCase().includes(wanted));
}

/** The State cell: a disabled account, one whose deletion did not finish (it offers only Delete
 * again, b2b UX review S4), an admin, or nothing. */
export function stateOf(account: Account): "disabled" | "deleting" | "admin" | "" {
  if (account.status === "deleting") {
    return "deleting";
  }
  if (account.status !== "enabled") {
    return "disabled";
  }
  return account.admin ? "admin" : "";
}

/** The rooms and bytes a Disable or Delete sentence names: the room table that stands under it
 * (the same answer, b2b UX review S2), until it has been read the accounts list's figures. */
export function roomTotals(
  rooms: readonly Room[] | null,
  account: Pick<Account, "rooms" | "bytes">,
): { count: number; bytes: number } {
  if (rooms === null) {
    return { count: account.rooms, bytes: account.bytes };
  }
  return { count: rooms.length, bytes: rooms.reduce((sum, room) => sum + room.bytes, 0) };
}

/** Whether a field keeps what the person typed after a commit: a refusal stands next to the text
 * as typed, until it is corrected or Escape restores the stored value (b2b UX review S6). */
export function editingAfter(outcome: "same" | "saved" | "refused" | "escape"): boolean {
  return outcome === "refused";
}

/** The text of a field: what was typed while it is being edited, else the stored value. */
export function fieldText(typed: string, stored: string, editing: boolean): string {
  return editing ? typed : stored;
}

/** The announcement a page change makes: the admin rights that ended say so once. */
export function announcementOf(before: AdminPage, after: AdminPage): "rightsEnded" | null {
  return after.ended && !before.ended ? "rightsEnded" : null;
}

/** The rows a scrolling table draws: `first..last` (end exclusive) of `count` rows of `rowHeight`
 * px in a frame of `viewport` px scrolled to `scrollTop`, with `overscan` rows each side. */
export function windowRange(
  scrollTop: number,
  viewport: number,
  rowHeight: number,
  count: number,
  overscan: number,
): { first: number; last: number } {
  const top = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const bottom = Math.min(count, Math.ceil((scrollTop + viewport) / rowHeight) + overscan);
  return { first: Math.min(top, count), last: Math.max(Math.min(top, count), bottom) };
}

/** The most rooms a table lists (the 10 largest; ux-notes 15.8, CLOUD-ROOMS-CAP). */
export const ROOMS_CAP = 10;

/** The rooms the warning lists, biggest first, and the summary of the others. */
export function capRooms(rooms: readonly Room[]): { shown: Room[]; more: { count: number; bytes: number } | null } {
  const sorted = [...rooms].sort((a, b) => b.bytes - a.bytes || a.id.localeCompare(b.id));
  const rest = sorted.slice(ROOMS_CAP);
  return {
    shown: sorted.slice(0, ROOMS_CAP),
    more: rest.length === 0 ? null : { count: rest.length, bytes: rest.reduce((sum, r) => sum + r.bytes, 0) },
  };
}

/** The Allow cell of a refused sign-in: no button (a disabled account is enabled in Accounts),
 * the button, or greyed with the reason's key. A provider filter refuses before an account is
 * considered, and Allow does not override it. */
export function allowState(reason: Refused["reason"]): "absent" | "button" | "limit" | "filter" {
  switch (reason) {
    case "no-account":
      return "button";
    case "disabled":
      return "absent";
    case "full":
      return "limit";
    default:
      return "filter";
  }
}

const GB = 1_000_000_000;
/** The least quota the cloud takes: 1,000,000 bytes, 0.001 GB. */
export const QUOTA_FLOOR = 1_000_000;

/** What a quota field's text means. `empty`: none (an account's or the total quota). */
export type QuotaRead = { kind: "empty" } | { kind: "bytes"; bytes: number } | { kind: "error"; key: "enterSize" | "sizeTooSmall" };

/** A size in GB as typed (a point or a comma for the decimals). */
export function parseGb(text: string): QuotaRead {
  const typed = text.trim().replace(",", ".");
  if (typed === "") {
    return { kind: "empty" };
  }
  if (!/^\d{1,6}(\.\d{1,9})?$/.test(typed)) {
    return { kind: "error", key: "enterSize" };
  }
  const bytes = Math.round(Number(typed) * GB);
  return bytes < QUOTA_FLOOR ? { kind: "error", key: "sizeTooSmall" } : { kind: "bytes", bytes };
}

/** The field's text for a quota in bytes: GB without trailing zeros; "" for none. */
export function gbText(bytes: number | null): string {
  return bytes === null ? "" : String(Number((bytes / GB).toFixed(9)));
}

/** What committing a quota field does: nothing when the text means what is already set. `allowNone`
 * is false for the room quota, which always has a value. */
export function quotaCommit(
  text: string,
  current: number | null,
  allowNone: boolean,
): { kind: "same" } | { kind: "send"; quota: number | null } | { kind: "error"; key: "enterSize" | "sizeTooSmall" } {
  const read = parseGb(text);
  if (read.kind === "error") {
    return read;
  }
  if (read.kind === "empty") {
    return allowNone ? (current === null ? { kind: "same" } : { kind: "send", quota: null }) : { kind: "error", key: "enterSize" };
  }
  return read.bytes === current ? { kind: "same" } : { kind: "send", quota: read.bytes };
}

/** The grace period's days: a whole number 0 to 365. */
export function parseGraceDays(text: string): number | null {
  const typed = text.trim();
  if (!/^\d{1,3}$/.test(typed)) {
    return null;
  }
  const days = Number(typed);
  return days <= 365 ? days : null;
}

/** The default of the confirm's grace field (`grace_days`). */
export const DEFAULT_GRACE_DAYS = 30;

/** `2027-01-13` as the cloud's setting names it (the UTC day of Unix seconds). */
export function isoDay(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toISOString().slice(0, 10);
}

/** A grace end as typed: a real calendar day `YYYY-MM-DD`, else `null`. Whether it is today or
 * later is the cloud's to say (`day-in-the-past`). */
export function parseGraceEnd(text: string): string | null {
  const typed = text.trim();
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(typed);
  if (match === null) {
    return null;
  }
  const date = new Date(`${typed}T00:00:00Z`);
  return Number.isNaN(date.getTime()) || date.toISOString().slice(0, 10) !== typed ? null : typed;
}

/** Whether the grace ended: its end (Unix seconds) is not after `now` (ms). */
export function graceEnded(end: number | null, now: number): boolean {
  return end !== null && end * 1000 <= now;
}

/** The key of the text a refusal word gets; `notConnected` is `devices_text("not-connected")`. */
export type RefusalKey =
  | "noProvider"
  | "noHttps"
  | "datePast"
  | "enterSize"
  | "enterDate"
  | "enterDays"
  | "storeFailed"
  | "unknownAccount"
  | "accountLimit"
  | "ownAccount"
  | "failed"
  | "notConnected";

/** Which field a word is for: `invalid` is the field's own "Enter ..." text. */
export function refusalKey(result: AdminResult<unknown>, invalid: RefusalKey = "failed"): RefusalKey | null {
  if (result.kind === "ok" || result.kind === "ended") {
    return null;
  }
  if (result.kind === "offline") {
    return "notConnected";
  }
  switch (result.word) {
    case "no-provider":
      return "noProvider";
    case "no-https":
      return "noHttps";
    case "day-in-the-past":
      return "datePast";
    case "store":
      return "storeFailed";
    case "unknown-account":
      return "unknownAccount";
    case "full":
      return "accountLimit";
    case "own-account":
      return "ownAccount";
    case "invalid":
      return invalid;
    default:
      return "failed";
  }
}

/** What takes the focus after an act on an account (ux-notes 15.8, 15.13): the control that is
 * there afterwards, because the one that was pressed is gone. */
export function focusAfter(act: "disabled" | "enabled" | "deleted" | "closed"): "enable" | "disable" | "filter" | "name" {
  switch (act) {
    case "disabled":
      return "enable";
    case "enabled":
      return "disable";
    case "deleted":
      return "filter";
    default:
      return "name";
  }
}

/** The details that are open after the person opens or closes `id`: one at a time. */
export function toggleDetails(open: string | null, id: string): string | null {
  return open === id ? null : id;
}

/** The details that stay open when the list changes: an account that left closes them. */
export function detailsAfterList(open: string | null, accounts: readonly Account[]): string | null {
  return open !== null && accounts.some((a) => a.id === open) ? open : null;
}

/** A refused sign-in row after Allow: the cell reads "Allowed" until the list is read again. */
export function allowedAfter(allowed: ReadonlySet<string>, ref: string): Set<string> {
  return new Set([...allowed, ref]);
}

/** The row an arrow key moves the focus to from row `index` of `count` (the keyboard way through a
 * table that draws only the rows in view); `null` for another key or no move. */
export function nextRow(index: number, key: string, count: number, page: number): number | null {
  const target =
    key === "ArrowDown"
      ? index + 1
      : key === "ArrowUp"
        ? index - 1
        : key === "PageDown"
          ? index + page
          : key === "PageUp"
            ? index - page
            : key === "Home"
              ? 0
              : key === "End"
                ? count - 1
                : index;
  const clamped = Math.max(0, Math.min(count - 1, target));
  return count === 0 || clamped === index ? null : clamped;
}

/** What an arrow key does in the accounts table: the row to focus, whether its name is drawn now
 * (focus it at once; the focus effect only runs after a state change, M2 of the b2b UX review),
 * and the scroll position that brings an undrawn or hidden row into view (`null`: none). */
export function rowStep(
  index: number,
  key: string,
  count: number,
  page: number,
  window: { first: number; last: number },
  scroll: { virtual: boolean; top: number; viewport: number; rowHeight: number },
): { to: number; drawn: boolean; scrollTop: number | null } | null {
  const to = nextRow(index, key, count, page);
  if (to === null) {
    return null;
  }
  const drawn = to >= window.first && to < window.last;
  const top = to * scroll.rowHeight;
  const hidden = top < scroll.top || top > scroll.top + scroll.viewport - 2 * scroll.rowHeight;
  return { to, drawn, scrollTop: scroll.virtual && hidden ? Math.max(0, top - scroll.rowHeight * 2) : null };
}

/** A table with more rows than this draws only the rows in view. */
export const VIRTUAL_FROM = 200;
