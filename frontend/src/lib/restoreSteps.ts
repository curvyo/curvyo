// What the restore form does with the stage of a running restore (`specs/yccg-cloud` ux-notes
// 17.5): pure, so the page's timer stays thin. The words are Rust's and passed in.

/** The stages `WasmRecoveryRestore.stage()` reports. */
export type RestoreStage = "reading" | "group" | "workspaces" | "done" | "failed";

/** How long the restore may take before this browser is added to the group (ms). */
export const RESTORE_MS = 30_000;

/** What one look at the restore asks the page to do. */
export type RestoreStep =
  | { kind: "wait" }
  | { kind: "join" }
  | { kind: "fail"; timeout: boolean }
  | { kind: "end"; waiting: number };

/** Looks at the stage: `joined` says whether the browser's own group was started already. */
export function restoreStep(stage: RestoreStage, joined: boolean, waiting: number, elapsedMs: number): RestoreStep {
  if (stage === "failed") {
    return { kind: "fail", timeout: false };
  }
  if (stage === "done") {
    return joined ? { kind: "end", waiting } : { kind: "join" };
  }
  if (stage === "workspaces") {
    return joined ? { kind: "wait" } : { kind: "join" };
  }
  return elapsedMs > RESTORE_MS && !joined ? { kind: "fail", timeout: true } : { kind: "wait" };
}

/** The key under which a cut-off restore is remembered, per group room. */
export const PARTLY_KEY = "curvyo.restore-partly";

/** What one look at a running restore shows of its progress, to tell a step from none. */
export function restoreKey(stage: RestoreStage, waiting: number): string {
  return `${stage}:${waiting}`;
}

/** Whether the rooms of this group that waited for a retry (30 s) start at once: this browser is in
 * its group and the restore added a room or ended since the last look (b4a UX review 2, m4). */
export function restoreWake(previous: string | null, key: string, joined: boolean): boolean {
  return joined && previous !== key;
}

/** Whether a refusal alert is swallowed: the relay says "not a participant" to a workspace room
 * the restore has not added this browser to yet. It stays quiet while a restore runs or its
 * cut-off line stands (17.5: nothing shows while that works; the line says what is missing). */
export function quietRefusal(text: string, notAdmitted: string, state: { running: boolean; partly: boolean }): boolean {
  return notAdmitted !== "" && text === notAdmitted && (state.running || state.partly);
}

/** How long "This browser joined your devices." stays as the hidden status (ms), as the other status
 * lines (ux-notes 17.5: once). */
export const JOINED_STATUS_MS = 5_000;

/** Whether the Restore my devices entry is not drawn: a restore runs or has just joined this
 * browser, and the group's own row is about to take its place (b4a UX review 3, N6). */
export function restoreOpenerHidden(running: boolean, joinedStatus: string): boolean {
  return running || joinedStatus !== "";
}

/** Whether the greyed Make's "Not connected." is left unsaid: the group that just joined has not
 * connected yet, and it will within a moment (b4a UX review 3, N6). */
export function quietNotConnected(reason: string, notConnected: string, justJoined: boolean): boolean {
  return justJoined && reason !== "" && reason === notConnected;
}

/** How long the restored browser's group may take to come online before the restore says it did
 * not join (ms): the founding's bound (`FOUND_MS`). */
export const JOIN_MS = 30_000;

/** What one look at the group a restore just joined says (UX review b4b pass 4, M1): `fail` when
 * there is no room to join (`""`), no group was made or the cloud refused or removed it, or it did
 * not come online in time; `store` once it is online (its keys and files are written next);
 * `wait` meanwhile. "Joined" is said only after `store` wrote them. */
export function restoreJoinStep(f: {
  room: string;
  made: boolean;
  online: boolean;
  refused: boolean;
  elapsedMs: number;
}): "wait" | "store" | "fail" {
  if (f.room === "" || !f.made || f.refused) {
    return "fail";
  }
  if (f.online) {
    return "store";
  }
  return f.elapsedMs >= JOIN_MS ? "fail" : "wait";
}

/** What a restore says at its end: `joined` only when the group is attached and stored here. */
export type RestoreJoin = "joined" | "failed";

/** Whether the group is drawn (its own row, Back up with passkey, Leave, the recovery code) or
 * still held back: a restore attached it but it is not online and stored yet (UX review b4b pass 5,
 * M1), so the browser does not look joined and the form keeps its "Adding..." line. */
export function groupDrawn(view: { removed?: boolean } | null | undefined, joining: boolean): boolean {
  return view != null && view.removed !== true && !joining;
}

/** What a passkey restore does when it finds this browser's group record (UX review b4b pass 7, N3):
 * `paired` only when the group is drawn (the true "paired already"); a record the page does not
 * show (a join that did not finish, or no record at all) is no pairing, so the restore goes on and
 * joins, as the recovery-code way always does. */
export function restoreRetry(f: { stored: boolean; shown: boolean }): "paired" | "restore" {
  return f.shown ? "paired" : "restore";
}

/** Whether this tab holds the browser's device lock (`pending` until the lock answered). */
export type DeviceTab = "mine" | "other" | "pending";

/** What the device lock's answer makes of this tab (UX review b4b pass 8, minors 1 and 2): the
 * holder is `mine`; a refused one is `other` and queues for the lock, so it becomes the device when
 * the tab holding it goes (a reload is not needed, and a development double run still ends `mine`). */
export function deviceTabOnAnswer(granted: boolean): { tab: "mine" | "other"; queue: boolean } {
  return granted ? { tab: "mine", queue: false } : { tab: "other", queue: true };
}

/** What a tab may do with a restore, Join, Start over's founding or the state S continuation (UX
 * review b4b pass 8, M1; criterion 39: two tabs are one device). Only the tab holding the lock acts;
 * the other tab's entries are greyed with the other-tab reason and the acting functions refuse too.
 * `retry` is what a passkey restore does when it finds the stored record: a tab that does not hold
 * the lock never joins (`paired`), the tab that does goes on unless its group is drawn or a join is
 * running (a failed join leaves no record and no drawn group: restore again). */
export function deviceTabRule(f: { lock: DeviceTab; stored: boolean; drawn: boolean; joining: boolean }): {
  offered: boolean;
  reason: "other-tab" | "";
  retry: "paired" | "restore";
} {
  if (f.lock !== "mine") {
    return { offered: false, reason: f.lock === "other" ? "other-tab" : "", retry: "paired" };
  }
  if (f.joining) {
    return { offered: false, reason: "", retry: "paired" };
  }
  return { offered: !f.drawn, reason: "", retry: restoreRetry({ stored: f.stored, shown: f.drawn }) };
}

/** The words of a restore that ran out of time (pass 5, minor 1): at the `group` stage the browser
 * is being added and the add may have been written, so the truth is the not-joined line (the list
 * names this browser; restore again with the same code); before it nothing was written. */
export function restoreTimeoutKey(stage: RestoreStage): "timeout" | "join-failed" {
  return stage === "group" ? "join-failed" : "timeout";
}

/** The rows My devices draws (UX review b4b pass 6, N1): the group's members only while the group
 * is drawn; while a restore holds it (or there is no group) the one placeholder row of this
 * browser, so no member is drawn as an unpaired "this device". */
export function deviceRowsShown<R extends { member: string }>(
  view: { rows: R[] } | null | undefined,
  drawn: boolean,
  placeholder: R,
): R[] {
  return drawn && view && view.rows.length > 0 ? view.rows : [placeholder];
}

/** React keys for a list whose texts may repeat (two workspaces of one name, two equal alerts):
 * the second and later get a `#n` suffix, so keys are unique and stable per position. */
export function uniqueKeys(texts: readonly string[]): string[] {
  const seen = new Map<string, number>();
  return texts.map((text) => {
    const n = seen.get(text) ?? 0;
    seen.set(text, n + 1);
    return n === 0 ? text : `${text}#${n}`;
  });
}

/** The group room the account block looks at (UX review b4b pass 6, N2): none while a restore holds
 * the group, so the word "Linked" and the Link row wait for the join's answer. */
export function accountGroupRoom(
  view: { room: string; removed?: boolean; deleted?: boolean } | null | undefined,
  joining: boolean,
): string {
  return groupDrawn(view, joining) && view?.deleted !== true ? (view?.room ?? "") : "";
}

/** The group a tab draws (c1 review R3, UX pass 5): the live group of the tab holding the device
 * lock; a tab without the lock draws the group as this browser saved it, read only, so it shows
 * the group's rows greyed with the other-tab reason and never "Only this device", Restore my
 * devices or Join, which would make a second device of one browser. */
export function tabGroupView<V>(lock: DeviceTab, live: V | null, saved: V | null): V | null {
  return live ?? (lock === "other" ? saved : null);
}

/** The saved group as a tab without the device lock draws it (c1 UX pass 6, N27): this tab has no
 * connection of the group, so it says nothing about who is online, how far a device is, or that
 * the group is offline; the other tab holds the device and its connection. */
export function quietSavedView<
  V extends { stateWord?: string; rows: { seen: string; details?: { name: string; state: string }[] }[] },
>(view: V): V {
  return {
    ...view,
    stateWord: "",
    rows: view.rows.map((row) => ({ ...row, seen: "", details: (row.details ?? []).map((d) => ({ ...d, state: "" })) })),
  };
}
