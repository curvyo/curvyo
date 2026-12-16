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
