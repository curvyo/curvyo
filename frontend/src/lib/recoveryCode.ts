// The recovery code's rules in the page (`specs/yccg-cloud/ux-notes.md` 17): when Make and New are
// greyed and why, where Restore my devices is offered, the two-step make form as a reducer, the
// "Some workspaces have not arrived" line and the once-per-session linking of held records. The
// words are Rust's (`recovery_code_text`); every function here takes them as arguments, so the
// rules run without the wasm module.

/** The words the make rule needs. */
export interface MakeWords {
  useWss: string;
  signIn: string;
  frozen: string;
  notConnected: string;
}

/** What the make rule looks at. */
export interface MakeFacts {
  /** The group's address is plain (R1). */
  plainGroup: boolean;
  online: boolean;
  /** The cloud refused this device: its kind and its state reason, or `null`. */
  access: { kind: string; reason: string } | null;
  /** The group's admin set was restored (ADR 0040 decision 8). */
  frozen: boolean;
}

/** Why Make or New is greyed (ux-notes 17.3's table, in its order), or `""` when it may open. */
export function makeReason(facts: MakeFacts, words: MakeWords): string {
  if (facts.plainGroup) {
    return words.useWss;
  }
  if (facts.access) {
    return facts.access.kind === "login-required" ? words.signIn : facts.access.reason;
  }
  if (facts.frozen) {
    return words.frozen;
  }
  return facts.online ? "" : words.notConnected;
}

/** The reason the Name field gives for greying pairing; Restore my devices does not need a name. */
export const ENTER_A_NAME = "Enter a name.";

/** Why Restore my devices is greyed, from the reason Add device shows: the same, except that a
 * missing name is no reason (the restore names the browser as the device name does; 17.4). */
export function restoreOpenerReason(joinReason: string): string {
  return joinReason === ENTER_A_NAME ? "" : joinReason;
}

/** A required cloud after the grace asks for a session before a code is shown (17.3): the
 * device's group session still works there when the group is linked, but the record write needs a
 * ticket. `login` is `undefined` where this page has no Account block. */
export function sessionNeeded(facts: { login: "off" | "optional" | "required" | undefined; signedIn: boolean; graceRunning: boolean }): boolean {
  return facts.login === "required" && !facts.signedIn && !facts.graceRunning;
}

/** The make reason with the session rule in its place of the table: after a plain address, before
 * every other cause. */
export function reasonWithSession(base: string, facts: { plainGroup: boolean; needed: boolean }, signIn: string): string {
  return facts.needed && !facts.plainGroup ? signIn : base;
}

/** The member ids of my group's recovery codes (the devices list's `recovery` field): the
 * participants of a workspace that are the code, not a person (b4a UX review 2, m7). */
export function recoveryMemberIds(view: { removed: boolean; recovery?: { member: string }[] } | null | undefined): Set<string> {
  return new Set(view && !view.removed ? (view.recovery ?? []).map((row) => row.member) : []);
}

/** Where Restore my devices is offered (ux-notes 17.1): the Account block's row for a signed-in
 * browser whose account has a linked group, My devices otherwise; never on a desktop and never in
 * a group. One at a time. */
export function restoreEntry(facts: {
  desktop: boolean;
  inGroup: boolean;
  signedIn: boolean;
  accountLinked: boolean;
}): "account" | "devices" | "none" {
  if (facts.desktop || facts.inGroup) {
    return "none";
  }
  return facts.signedIn && facts.accountLinked ? "account" : "devices";
}

/** The two places of the make form (ux-notes 19.4). */
export type MakePlace = "account" | "devices";

/** The make form (ux-notes 17.3): the code is drawn at open and kept in memory only. */
export interface MakeForm {
  /** Where the form is open: the Account block right after Start in this browser, or My devices. */
  where: MakePlace;
  step: 1 | 2;
  /** The grouped code, shown in step 1 only; `""` once the form closed. */
  code: string;
  /** A code exists already: step 1 adds the second sentence. */
  replaces: boolean;
  typed: string;
  /** Where the caret goes in the typed field after the regroup (UTF-16 units). */
  caret: number;
  saving: boolean;
  /** The line under the field or the buttons, `""` when none. */
  error: string;
  copied: boolean;
}

export function openMake(code: string, replaces: boolean, where: MakePlace = "devices"): MakeForm {
  return { where, step: 1, code, replaces, typed: "", caret: 0, saving: false, error: "", copied: false };
}

/** Step 1 to step 2: the code leaves the screen, the person types it. */
export function toStep2(form: MakeForm): MakeForm {
  return form.saving ? form : { ...form, step: 2, typed: "", caret: 0, error: "" };
}

/** Back shows step 1 with the same code. */
export function toStep1(form: MakeForm): MakeForm {
  return form.saving ? form : { ...form, step: 1, typed: "", caret: 0, error: "" };
}

/** The step 2 field changed: `text` as shown (regrouped) and its caret. */
export function typed(form: MakeForm, text: string, caret = text.length): MakeForm {
  return form.saving ? form : { ...form, typed: text, caret, error: "" };
}

/** Escape: step 2 is Back, step 1 closes (`null`); nothing while saving. */
export function escapeMake(form: MakeForm): MakeForm | null {
  if (form.saving) {
    return form;
  }
  return form.step === 2 ? toStep1(form) : null;
}

/** Save code pressed: a mismatch keeps the text and says so; a match starts the save. */
export function startSave(form: MakeForm, matches: boolean, noMatch: string): { form: MakeForm; go: boolean } {
  if (form.saving || form.step !== 2) {
    return { form, go: false };
  }
  return matches ? { form: { ...form, saving: true, error: "" }, go: true } : { form: { ...form, error: noMatch }, go: false };
}

/** The save ended: closed on success (`null`, the code is dropped), else the same code is kept
 * and Save code is the retry. */
export function endSave(form: MakeForm, ok: boolean, notSaved: string): MakeForm | null {
  return ok ? null : { ...form, saving: false, error: notSaved };
}

/** The line "Some workspaces have not arrived on this browser." shows while the flag stands and a
 * synced workspace of the group has no line of this device yet (`detailLines` of the own row). */
export function partlyShown(flag: boolean, onWorkspaces: number, ownDetailLines: number, running = false): boolean {
  // Nothing shows while the restore itself runs: it is not cut off yet (17.5).
  return flag && !running && onWorkspaces > 0 && ownDetailLines < onWorkspaces;
}

/** The records a session still has to link: `held` ids (hex) not linked for `account` yet. */
export function pendingLinks(held: readonly string[], done: ReadonlySet<string>, account: string): string[] {
  return held.filter((id) => !done.has(linkKey(id, account)));
}

export function linkKey(id: string, account: string): string {
  return `${id}:${account}`;
}

/** The text file's download as a data URL's parts: where the code goes outside Curvyo is the
 * security document's §5.5; the page keeps no copy. */
export function textFileBlob(text: string): Blob {
  return new Blob([text], { type: "text/plain;charset=utf-8" });
}

/** The one line under a recovery code field (ux-notes 17.5): the first character outside the
 * alphabet by name, else a 27th character as "A recovery code has 26 characters.", else none. */
export function codeFieldLine(read: { count: number; foreign: string }, tooLong: string): string {
  if (read.foreign !== "") {
    return read.foreign;
  }
  return read.count > 26 ? tooLong : "";
}

/** The key of the backup records to link now (ux-notes 17.6): `""` while nothing is to be linked
 * (signed out, the group not the account's, offline), else the group and its code members. The
 * page links its held records whenever the key differs from the last one it linked under: at
 * Link to my account (the group becomes the account's), once per session (the first key), and
 * after a code is made or replaced (its member changes). A passkey backup links itself. */
export function linkRunKey(facts: { signedIn: boolean; linked: boolean; online: boolean; room: string; codes: readonly string[] }): string {
  if (!facts.signedIn || !facts.linked || !facts.online || facts.room === "") {
    return "";
  }
  return `${facts.room}|${[...facts.codes].sort().join(",")}`;
}

/** Whether to link now: a key to link under that was not linked yet. */
export function linkDue(key: string, last: string): boolean {
  return key !== "" && key !== last;
}

/** The membership notices of a workspace without those about a recovery code: the code is a member
 * of the workspace room as an admin, but no device and no person, so its admission, its role and
 * its removal are no history line (b4a UX review 3, m5). */
export function withoutCodeNotices<T extends { member?: string }>(notices: T[], codes: readonly string[]): T[] {
  return notices.filter((notice) => notice.member === undefined || !codes.includes(notice.member));
}

/** The maker's group for the second-admin lines: the devices and the recovery codes, which belong
 * to the maker too (a workspace whose admins are this device and its code has no second person). */
export function ownGroupWithCodes(devices: readonly string[], codes: readonly string[]): string[] {
  return [...devices, ...codes.filter((code) => !devices.includes(code))];
}

/** The participants of a workspace that are neither this device, nor one of my devices, nor one of
 * my recovery codes (also removed ones): the people who make a workspace "Shared". The one rule
 * every "only my devices" decision reads (b4a UX fourth pass, M5). */
export function foreignParticipants<T extends { self: boolean; member: string }>(
  participants: readonly T[],
  mine: ReadonlySet<string>,
  codes: readonly string[],
): T[] {
  return participants.filter((p) => !p.self && !mine.has(p.member) && !codes.includes(p.member));
}

/** The number a "Synced, N devices" header shows: the participants without the recovery codes. */
export function ownDeviceCount(participants: readonly { member: string }[], codes: readonly string[]): number {
  return participants.filter((p) => !codes.includes(p.member)).length;
}

/** How many devices a "Synced, N devices" header names, `undefined` when the workspace is not only
 * the maker's or not settled (0096 ux-notes 5.3 and 6.1; settled is the session's one state:
 * online, swept, nothing waiting, refused or received, `specs/yccg-cloud/adrs.md` note 2026-12-17). */
export function syncedDeviceCount(facts: {
  mine: ReadonlySet<string>;
  codes: readonly string[];
  participants: readonly { self: boolean; member: string }[];
  settled: boolean;
}): number | undefined {
  const onlyMine = foreignParticipants(facts.participants, facts.mine, facts.codes).length === 0;
  const devices = ownDeviceCount(facts.participants, facts.codes);
  return facts.mine.size > 0 && devices > 0 && onlyMine && facts.settled ? devices : undefined;
}

/** Whether the group's own acts (Make a recovery code, Back up with passkey) are offered: not for a
 * group that is gone, removed or deleted by the cloud. Its alert stands instead, and a reason such
 * as "Not connected" would be false while the page is connected (UX review b4b third pass, M2). */
export function groupActsOffered(view: { removed?: boolean; deleted?: boolean } | null | undefined): boolean {
  return view != null && view.removed !== true && view.deleted !== true;
}

/** Which acts My devices offers (UX review b4b pass 4, minor 3), one rule for all of them: `own`
 * the group's own acts (Make a recovery code, Back up with passkey) as `groupActsOffered`;
 * `remove` Remove <device> and Remove of the recovery code, only in a group that is neither
 * removed nor deleted; `add` Add device, offered with no group too (a desktop starts one), never
 * while a deleted group's alert stands (its pairing code would name a dead group). */
export function groupActs(view: { removed?: boolean; deleted?: boolean } | null | undefined): {
  own: boolean;
  remove: boolean;
  add: boolean;
} {
  const own = groupActsOffered(view);
  return { own, remove: own, add: view?.deleted !== true };
}
