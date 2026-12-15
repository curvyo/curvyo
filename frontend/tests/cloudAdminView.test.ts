// The cloud admin view's rules (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10, 15.13).
import assert from "node:assert/strict";
import { test } from "node:test";

import type { Account, Room } from "../src/lib/cloudAdmin.ts";
import {
  ADMIN_INTENT,
  ROOMS_CAP,
  VIEW,
  allowState,
  allowedAfter,
  capRooms,
  announcementOf,
  detailsAfterList,
  editingAfter,
  fieldText,
  roomTotals,
  rowStep,
  filterAccounts,
  focusAfter,
  gbText,
  graceEnded,
  isAdminEntry,
  nextRow,
  isoDay,
  pageAfterCall,
  pageAfterMe,
  parseGb,
  parseGraceDays,
  parseGraceEnd,
  quotaCommit,
  readIntent,
  refusalKey,
  sortAccounts,
  stateOf,
  toggleDetails,
  windowRange,
  writeIntent,
} from "../src/lib/cloudAdminView.ts";

const account = (extra: Partial<Account>): Account => ({
  id: "a1", name: "marc", provider: "Keycloak", created: "2026-12-01", lastSignIn: "2026-12-10",
  admin: false, own: false, rooms: 0, bytes: 0, quota: null, status: "enabled", ...extra,
});
const room = (id: string, bytes: number): Room => ({ id, bytes, lastWrite: "", members: 1, online: 0, alsoUsedBy: [], withoutAccount: 0 });

test("only the fragment or the return of an admin sign-in makes an admin page", () => {
  assert.equal(isAdminEntry("#admin", false), true);
  assert.equal(isAdminEntry("", false), false);
  assert.equal(isAdminEntry("#signin=ok&provider=k", false), false);
  assert.equal(isAdminEntry("#signin=ok&provider=k", true), true);
  assert.equal(isAdminEntry("#delete=deleted", true), false);
  assert.equal(isAdminEntry("#admin2", false), false);
});

test("the admin intent is kept per tab and storage that throws means none", () => {
  const data = new Map<string, string>();
  const storage = { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => void data.set(k, v), removeItem: (k: string) => void data.delete(k) };
  assert.equal(readIntent(() => storage), false);
  writeIntent(() => storage, true);
  assert.equal(data.get(ADMIN_INTENT), "admin");
  assert.equal(readIntent(() => storage), true);
  writeIntent(() => storage, false);
  assert.equal(readIntent(() => storage), false);
  const broken = () => { throw new Error("blocked"); };
  assert.equal(readIntent(broken), false);
  writeIntent(broken, true);
});

test("the admin window decides the page: view, fresh sign-in, or the editor with no trace", () => {
  assert.equal(pageAfterMe("active"), "view");
  assert.equal(pageAfterMe("renew"), "fresh");
  assert.equal(pageAfterMe("none"), "editor");
});

test("an ended answer turns the view into the fresh sign-in, any other leaves it", () => {
  assert.deepEqual(pageAfterCall(VIEW, { kind: "ended" }), { phase: "fresh", ended: true });
  assert.deepEqual(pageAfterCall(VIEW, { kind: "ok", value: 1 }), VIEW);
  assert.deepEqual(pageAfterCall(VIEW, { kind: "word", word: "store" }), VIEW);
  assert.deepEqual(pageAfterCall(VIEW, { kind: "offline" }), VIEW);
});

test("accounts are sorted by the latest sign-in, newest first", () => {
  const list = [account({ id: "1", name: "b", lastSignIn: "2026-12-01" }), account({ id: "2", name: "a", lastSignIn: "2026-12-12" }), account({ id: "3", name: "a", lastSignIn: "2026-12-01" })];
  assert.deepEqual(sortAccounts(list).map((a) => a.id), ["2", "3", "1"]);
});

test("the filter matches the display name case-insensitively as typed", () => {
  const list = [account({ id: "1", name: "Marc" }), account({ id: "2", name: "Ben" }), account({ id: "3", name: "marcia" })];
  assert.deepEqual(filterAccounts(list, "MARC").map((a) => a.id), ["1", "3"]);
  assert.deepEqual(filterAccounts(list, "").map((a) => a.id), ["1", "2", "3"]);
  assert.deepEqual(filterAccounts(list, "zz"), []);
  assert.deepEqual(filterAccounts(list, " ").length, 0);
});

test("the state cell says disabled, admin or nothing", () => {
  assert.equal(stateOf(account({})), "");
  assert.equal(stateOf(account({ admin: true })), "admin");
  assert.equal(stateOf(account({ status: "disabled", admin: true })), "disabled");
  assert.equal(stateOf(account({ status: "deleting" })), "deleting");
  assert.equal(stateOf(account({ status: "deleting", admin: true })), "deleting");
});

test("the window draws the rows in view with an overscan and never past the list", () => {
  assert.deepEqual(windowRange(0, 320, 32, 10_000, 5), { first: 0, last: 15 });
  assert.deepEqual(windowRange(3200, 320, 32, 10_000, 5), { first: 95, last: 115 });
  assert.deepEqual(windowRange(0, 320, 32, 4, 5), { first: 0, last: 4 });
  assert.deepEqual(windowRange(9_999_999, 320, 32, 100, 5), { first: 100, last: 100 });
  assert.deepEqual(windowRange(0, 320, 32, 0, 5), { first: 0, last: 0 });
});

test("a room table lists the 10 largest and sums the rest", () => {
  const few = [room("a", 1), room("b", 3)];
  assert.deepEqual(capRooms(few), { shown: [room("b", 3), room("a", 1)], more: null });
  const many = Array.from({ length: 24 }, (_, i) => room(`r${String(i).padStart(2, "0")}`, (i + 1) * 100));
  const capped = capRooms(many);
  assert.equal(capped.shown.length, ROOMS_CAP);
  assert.equal(capped.shown[0].bytes, 2400);
  assert.equal(capped.shown[9].bytes, 1500);
  assert.deepEqual(capped.more, { count: 14, bytes: (1400 * 15) / 2 });
  assert.equal(capRooms(Array.from({ length: 10 }, (_, i) => room(String(i), i))).more, null);
});

test("Allow is a button only for a refusal for want of an account", () => {
  assert.equal(allowState("no-account"), "button");
  assert.equal(allowState("disabled"), "absent");
  assert.equal(allowState("full"), "limit");
  assert.equal(allowState("email-domain"), "filter");
  assert.equal(allowState("group"), "filter");
  assert.deepEqual([...allowedAfter(new Set(["A"]), "B")].sort(), ["A", "B"]);
});

test("a quota is a size in GB from 0.001, with a point or a comma", () => {
  assert.deepEqual(parseGb("5"), { kind: "bytes", bytes: 5_000_000_000 });
  assert.deepEqual(parseGb(" 0,5 "), { kind: "bytes", bytes: 500_000_000 });
  assert.deepEqual(parseGb("0.001"), { kind: "bytes", bytes: 1_000_000 });
  assert.deepEqual(parseGb("0.0009"), { kind: "error", key: "sizeTooSmall" });
  assert.deepEqual(parseGb("0"), { kind: "error", key: "sizeTooSmall" });
  assert.deepEqual(parseGb(""), { kind: "empty" });
  for (const bad of ["abc", "-1", "1e3", "1.2.3", "5 GB", "1,000"]) {
    assert.deepEqual(parseGb(bad), bad === "1,000" ? { kind: "bytes", bytes: 1_000_000_000 } : { kind: "error", key: "enterSize" }, bad);
  }
});

test("the field's text for a quota drops trailing zeros", () => {
  assert.equal(gbText(5_000_000_000), "5");
  assert.equal(gbText(2_500_000_000), "2.5");
  assert.equal(gbText(1_000_000), "0.001");
  assert.equal(gbText(null), "");
});

test("committing a quota sends only a change, and the room quota is never empty", () => {
  assert.deepEqual(quotaCommit("5", 5_000_000_000, true), { kind: "same" });
  assert.deepEqual(quotaCommit("6", 5_000_000_000, true), { kind: "send", quota: 6_000_000_000 });
  assert.deepEqual(quotaCommit("", 5_000_000_000, true), { kind: "send", quota: null });
  assert.deepEqual(quotaCommit("", null, true), { kind: "same" });
  assert.deepEqual(quotaCommit("", 2_000_000_000, false), { kind: "error", key: "enterSize" });
  assert.deepEqual(quotaCommit("x", null, true), { kind: "error", key: "enterSize" });
});

test("the grace period is a whole number of days from 0 to 365", () => {
  assert.equal(parseGraceDays("30"), 30);
  assert.equal(parseGraceDays(" 0 "), 0);
  assert.equal(parseGraceDays("365"), 365);
  assert.equal(parseGraceDays("366"), null);
  assert.equal(parseGraceDays("-1"), null);
  assert.equal(parseGraceDays("1.5"), null);
  assert.equal(parseGraceDays(""), null);
});

test("a grace end is a real calendar day as typed", () => {
  assert.equal(parseGraceEnd("2027-01-13"), "2027-01-13");
  assert.equal(parseGraceEnd(" 2027-01-13 "), "2027-01-13");
  assert.equal(parseGraceEnd("2027-02-30"), null);
  assert.equal(parseGraceEnd("2027-1-3"), null);
  assert.equal(parseGraceEnd("13.01.2027"), null);
  assert.equal(parseGraceEnd("soon"), null);
});

test("the setting's second is shown as its UTC day and the grace ends at that second", () => {
  assert.equal(isoDay(1_799_798_400), "2027-01-13");
  assert.equal(isoDay(1_799_798_399), "2027-01-12");
  assert.equal(graceEnded(1_799_798_400, 1_799_798_400_000), true);
  assert.equal(graceEnded(1_799_798_400, 1_799_798_399_999), false);
  assert.equal(graceEnded(null, 1), false);
});

test("each refusal word of the cloud has its text key", () => {
  const word = (w: string) => ({ kind: "word" as const, word: w });
  assert.equal(refusalKey(word("no-provider")), "noProvider");
  assert.equal(refusalKey(word("no-https")), "noHttps");
  assert.equal(refusalKey(word("day-in-the-past")), "datePast");
  assert.equal(refusalKey(word("store")), "storeFailed");
  assert.equal(refusalKey(word("unknown-account")), "unknownAccount");
  assert.equal(refusalKey(word("full")), "accountLimit");
  assert.equal(refusalKey(word("own-account")), "ownAccount");
  assert.equal(refusalKey(word("invalid"), "enterDate"), "enterDate");
  assert.equal(refusalKey(word("invalid")), "failed");
  assert.equal(refusalKey(word("not-required")), "failed");
  assert.equal(refusalKey({ kind: "offline" }), "notConnected");
  assert.equal(refusalKey({ kind: "ok", value: 1 }), null);
  assert.equal(refusalKey({ kind: "ended" }), null);
});

test("the focus goes to the control that is there after the act", () => {
  assert.equal(focusAfter("disabled"), "enable");
  assert.equal(focusAfter("enabled"), "disable");
  assert.equal(focusAfter("deleted"), "filter");
  assert.equal(focusAfter("closed"), "name");
});

test("one account's details are open at a time and a deleted one closes them", () => {
  assert.equal(toggleDetails(null, "a"), "a");
  assert.equal(toggleDetails("a", "a"), null);
  assert.equal(toggleDetails("a", "b"), "b");
  assert.equal(detailsAfterList("a", [account({ id: "a" })]), "a");
  assert.equal(detailsAfterList("a", [account({ id: "b" })]), null);
  assert.equal(detailsAfterList(null, []), null);
});

test("the arrows move through the rows, clamped, and other keys do nothing", () => {
  assert.equal(nextRow(0, "ArrowDown", 5, 4), 1);
  assert.equal(nextRow(4, "ArrowDown", 5, 4), null);
  assert.equal(nextRow(0, "ArrowUp", 5, 4), null);
  assert.equal(nextRow(3, "ArrowUp", 5, 4), 2);
  assert.equal(nextRow(1, "PageDown", 100, 8), 9);
  assert.equal(nextRow(95, "PageDown", 100, 8), 99);
  assert.equal(nextRow(5, "PageUp", 100, 8), 0);
  assert.equal(nextRow(50, "Home", 100, 8), 0);
  assert.equal(nextRow(50, "End", 100, 8), 99);
  assert.equal(nextRow(2, "Enter", 5, 4), null);
  assert.equal(nextRow(0, "ArrowDown", 0, 4), null);
});

test("S4: a deleting account reads its own state word, not Disabled", () => {
  assert.equal(stateOf(account({ status: "deleting" })), "deleting");
  assert.equal(stateOf(account({ status: "disabled" })), "disabled");
});

test("S2: the Disable and Delete sentences count the rooms of the table that stands under them", () => {
  const stale = { rooms: 0, bytes: 0 };
  assert.deepEqual(roomTotals(null, { rooms: 3, bytes: 99 }), { count: 3, bytes: 99 });
  assert.deepEqual(roomTotals([room("a", 68_000)], stale), { count: 1, bytes: 68_000 });
  assert.deepEqual(roomTotals([room("a", 5), room("b", 7)], { rooms: 1, bytes: 1 }), { count: 2, bytes: 12 });
  assert.deepEqual(roomTotals([], { rooms: 4, bytes: 4 }), { count: 0, bytes: 0 });
});

test("S6: a refused field keeps what was typed; saving, no change and Escape show the stored value", () => {
  assert.equal(editingAfter("refused"), true);
  for (const outcome of ["same", "saved", "escape"] as const) {
    assert.equal(editingAfter(outcome), false, outcome);
  }
  assert.equal(fieldText("14.01.2027", "2027-01-14", editingAfter("refused")), "14.01.2027");
  assert.equal(fieldText("0.0001", "2", editingAfter("refused")), "0.0001");
  assert.equal(fieldText("14.01.2027", "2027-01-14", editingAfter("escape")), "2027-01-14");
});

test("S1: admin rights that ended are announced once, when the page turns into the fresh sign-in", () => {
  const fresh = { phase: "fresh", ended: true } as const;
  assert.equal(announcementOf(VIEW, fresh), "rightsEnded");
  assert.equal(announcementOf(fresh, fresh), null, "a later call does not announce again");
  assert.equal(announcementOf(VIEW, VIEW), null);
  assert.equal(announcementOf(VIEW, { phase: "fresh", ended: false }), null, "the 12-hour sentence is not an event");
});

test("M2: an arrow key focuses a drawn row at once and scrolls only a row that is hidden or not drawn", () => {
  const all = { first: 0, last: 30 };
  const flat = { virtual: false, top: 0, viewport: 420, rowHeight: 32 };
  assert.deepEqual(rowStep(2, "ArrowDown", 30, 8, all, flat), { to: 3, drawn: true, scrollTop: null });
  assert.deepEqual(rowStep(5, "ArrowUp", 30, 8, all, flat), { to: 4, drawn: true, scrollTop: null });
  assert.deepEqual(rowStep(5, "PageDown", 30, 8, all, flat), { to: 13, drawn: true, scrollTop: null });
  assert.equal(rowStep(29, "ArrowDown", 30, 8, all, flat), null);
  // 10,000 rows: the window is rows 95 to 115 (scrollTop 3200, overscan 5); row 100 is drawn and in view.
  const win = windowRange(3200, 320, 32, 10_000, 5);
  const virtual = { virtual: true, top: 3200, viewport: 320, rowHeight: 32 };
  assert.deepEqual(rowStep(100, "ArrowDown", 10_000, 8, win, virtual), { to: 101, drawn: true, scrollTop: null });
  // The last visible row's neighbour is drawn (overscan) but below the viewport: focus it and scroll.
  assert.deepEqual(rowStep(109, "ArrowDown", 10_000, 8, win, virtual), { to: 110, drawn: true, scrollTop: 3456 });
  // PageDown past the window: not drawn, so the focus waits for the scroll.
  assert.deepEqual(rowStep(112, "PageDown", 10_000, 8, win, virtual), { to: 120, drawn: false, scrollTop: 3776 });
  assert.deepEqual(rowStep(3, "End", 10_000, 8, win, virtual), { to: 9_999, drawn: false, scrollTop: 9_999 * 32 - 64 });
});
