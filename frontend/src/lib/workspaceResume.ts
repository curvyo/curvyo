// Reconnecting the workspace that was just opened (`specs/yccg-cloud` c1 UX pass 1, finding 12):
// the editor's session is `null` while a document is being attached, and a workspace opened in
// that moment found no session, gave up and stayed unlinked until a reload. Pure and free of
// imports so the node tests run it.

/** Each wait of `settled`, in milliseconds, and how many. */
export const SETTLE_STEP_MS = 50;
export const SETTLE_TRIES = 60;

/** The value `get` returns once it is not `null`, asking again after `wait(SETTLE_STEP_MS)` up to
 * `SETTLE_TRIES` times; `null` when it never is. */
export async function settled<T>(get: () => T | null, wait: (ms: number) => Promise<void>): Promise<T | null> {
  for (let tries = 0; tries < SETTLE_TRIES; tries += 1) {
    const value = get();
    if (value !== null) {
      return value;
    }
    await wait(SETTLE_STEP_MS);
  }
  return get();
}

/** What a resume has to do for the session it found: `go` when it is unlinked, `skip` when it
 * carries the link (or a join is under way). */
export function resumeStep(session: { linked: boolean } | null, joining: boolean): "go" | "skip" {
  return session === null || session.linked || joining ? "skip" : "go";
}

/** What a resume does with the link the editor's session carries (c1 UX pass 4, N16 and N18):
 * `take` when it carries none, `keep` when it carries the opened workspace's, `replace` when it
 * carries another workspace's (that one goes on in the background, then the opened one's link is
 * taken). `linkedRoom` is `null` without a link, `""` for a link that is no workspace's. */
export function linkAction(linkedRoom: string | null, openedRoom: string): "take" | "keep" | "replace" {
  if (linkedRoom === null) {
    return "take";
  }
  return linkedRoom === "" || linkedRoom === openedRoom ? "keep" : "replace";
}

/** Runs the calls of `work` one after the other (c1 UX pass 4, N16): two resumes that overlapped
 * both found the session unlinked and made two holders of one workspace, which stored a refused
 * picture twice. Each call waits for the one before it; a failure does not stop the next. */
export function serial(work: () => Promise<void>): () => Promise<void> {
  let last: Promise<void> = Promise.resolve();
  return () => {
    const next = last.then(work, work);
    last = next.catch(() => undefined);
    return next;
  };
}

/** The room (hex) a marker's `share.json` names, `""` when it names none or does not read. */
export function markerRoomOf(shareJson: ArrayLike<number>): string {
  try {
    const parsed = JSON.parse(new TextDecoder().decode(Uint8Array.from(shareJson))) as { room?: unknown };
    return typeof parsed.room === "string" ? parsed.room : "";
  } catch {
    return "";
  }
}

/** Whether a browser workspace's marker belongs to another workspace (c1 UX pass 5, N20): a
 * browser workspace is stored under its room's id, so a marker naming another room was written
 * into it by mistake. Such a marker is never written, and one found is dropped and the workspace
 * arrives again from the room. */
export function foreignMarker(markerRoom: string, workspaceId: string): boolean {
  return markerRoom !== "" && workspaceId !== "" && markerRoom !== workspaceId;
}

/** Whether a stored marker cannot resume its workspace (c1 fix round 7): its list is missing or
 * empty, as a write cut between `share.json` and `list.loro` left W2's F1x68 in the round 6 kit
 * run. Such a marker is dropped and the workspace arrives again from its room, never left to
 * fail its resume silently at every start. */
export function markerIncomplete(marker: { share_json: ArrayLike<number>; list?: ArrayLike<number> }): boolean {
  return markerRoomOf(marker.share_json) === "" || (marker.list?.length ?? 0) === 0;
}
