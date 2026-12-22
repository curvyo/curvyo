// Which workspace and document the editor is bound to (`specs/yccg-cloud` c1 fix round 4, UX pass 4
// N12, N14, N18): one pure state machine for the row press, New workspace, Save to cloud, the
// unsaved-changes question and the saves around them. The hooks feed it events and run the effects
// it returns; nothing else decides what opens. Pure and free of imports so the node tests run it.
//
// Rules it holds:
// - one switch at a time; a row press during one is queued (the latest wins) and runs after it;
// - the unsaved-changes question is asked at most once per project, never after it was answered,
//   after a save of it or after Save to cloud made it the cloud document;
// - a save in flight ends before the bound workspace is released, so it saves the old project;
// - the list's selection, the header and the bound session read the one `bound` place;
// - Save to cloud opens the workspace it stored into, never the open one.

/** A workspace, and the document in it (`null`: the workspace opens without one). */
export interface Place {
  id: string;
  path: readonly string[] | null;
  /** The desktop's cloud row press: the synced workspace whose arrival the open waits for, so its
   * folder never opens before it holds its marker (c1 fix round 9, N39). */
  room?: string;
}

/** The document a row press opens in the workspace it opens (`ux-notes.md` 18.3, c1 UX pass 5
 * N19): the most recently modified one, the first by path among equals; `null` when the
 * workspace holds no document. */
export function documentToOpen(
  entries: readonly { path: readonly string[]; kind: string; modified: number }[],
): readonly string[] | null {
  let best: { path: readonly string[]; modified: number } | null = null;
  for (const entry of entries) {
    if (entry.kind !== "document") {
      continue;
    }
    const later = best === null || entry.modified > best.modified;
    const first = best !== null && entry.modified === best.modified && entry.path.join("/") < best.path.join("/");
    if (later || first) {
      best = { path: entry.path, modified: entry.modified };
    }
  }
  return best ? best.path : null;
}

/** What a press on the open workspace's own row opens (`ux-notes.md` 18.3, c1 UX pass 10 N48): its
 * most recent document while none of its documents is open (after Close), else `null`, and the press
 * moves the focus into the tree. */
export function openRowOpens(
  openPath: readonly string[] | null,
  entries: Parameters<typeof documentToOpen>[0],
): readonly string[] | null {
  return openPath === null ? documentToOpen(entries) : null;
}

/** What a switch is for; `ticket` names the caller that waits for its outcome. */
export type Target =
  | { kind: "open"; place: Place; ticket: number }
  | { kind: "make"; ticket: number }
  | { kind: "cloud-save"; id: string; ticket: number };

/** Where the one switch stands. */
export type Step =
  | { kind: "idle" }
  /** A save runs: the question (or the switch) waits for it. */
  | { kind: "before-ask"; target: Target }
  | { kind: "asking"; target: Target }
  | { kind: "making"; ticket: number }
  | { kind: "storing"; id: string; ticket: number }
  /** `started` once the open effect went out; `resaved` once the extra save was asked for. */
  | { kind: "opening"; place: Place; ticket: number; started: boolean; resaved: boolean };

export interface SwitchState {
  /** What the editor is bound to: the header, the list's selection and the session's link. */
  bound: Place | null;
  step: Step;
  /** A row press made during a switch. */
  queued: { place: Place; ticket: number } | null;
  /** A save of the open project is in flight. */
  saving: boolean;
  /** The open project has unsaved changes. */
  dirty: boolean;
  /** Counts the projects the editor held: each open is a new one. */
  project: number;
  /** The question was answered for project `project` (or a save made it moot), and how. */
  answered: { project: number; how: "save" | "discard" | "cloud" } | null;
}

export type SwitchEvent =
  /** A row press, or an open of a document of a stored workspace (Open source). */
  | { kind: "press"; place: Place; ticket: number; dirty: boolean }
  /** New workspace's Create. */
  | { kind: "make"; ticket: number; dirty: boolean }
  | { kind: "made"; id: string; path: readonly string[] }
  | { kind: "make-failed" }
  /** Save to cloud's Save, into workspace `id`. */
  | { kind: "cloud-save"; id: string; ticket: number }
  /** The document was stored at `path` of the picked workspace. */
  | { kind: "stored"; path: readonly string[] }
  | { kind: "store-failed" }
  | { kind: "answer"; how: "save" | "discard" | "cancel" }
  | { kind: "save-started" }
  | { kind: "save-done"; ok: boolean }
  | { kind: "dirtied" }
  /** The open effect ended: the place is open and the editor's session is its document's. */
  | { kind: "opened"; place: Place }
  /** The open effect failed; `released` when the bound workspace was let go before. */
  | { kind: "open-failed"; released: boolean }
  /** The workspace was closed, or another way (the desktop's picker, a join) opened one: nothing
   * is bound by a switch now. */
  | { kind: "closed" }
  /** The page started again. */
  | { kind: "reload" };

export type Effect =
  /** Show the unsaved-changes question. */
  | { kind: "ask"; ticket: number }
  /** Save the old project once more before it is let go (it changed after the answer Save). */
  | { kind: "save" }
  /** Make the new workspace (New workspace's attempt). */
  | { kind: "make"; ticket: number }
  /** Store the document into workspace `id` (Save to cloud). */
  | { kind: "store"; id: string; ticket: number }
  /** Let the bound workspace go when `release`, empty the project and open `place`. */
  | { kind: "open"; place: Place; ticket: number; release: boolean }
  /** The editor's session takes `place.id`'s link (and only that one). */
  | { kind: "bind"; place: Place }
  /** The caller of `ticket` learns the outcome. */
  | { kind: "settled"; ticket: number; ok: boolean }
  /** A New workspace or Save to cloud that cannot start while a switch runs. */
  | { kind: "refused"; ticket: number };

export function initialSwitch(): SwitchState {
  return { bound: null, step: { kind: "idle" }, queued: null, saving: false, dirty: false, project: 0, answered: null };
}

function samePath(a: readonly string[] | null, b: readonly string[] | null): boolean {
  return a === null || b === null ? a === b : a.length === b.length && a.every((part, i) => part === b[i]);
}

/** Whether `place` is what the editor is bound to already. */
function isBound(state: SwitchState, place: Place): boolean {
  return state.bound !== null && state.bound.id === place.id && (place.path === null || samePath(state.bound.path, place.path));
}

function ticketOf(target: Target): number {
  return target.ticket;
}

/** One event: the next state and the effects to run, in order. */
export function switchStep(state: SwitchState, event: SwitchEvent): { state: SwitchState; effects: Effect[] } {
  const next: SwitchState = { ...state };
  const effects: Effect[] = [];
  apply(next, event, effects);
  return { state: next, effects };
}

function apply(s: SwitchState, event: SwitchEvent, out: Effect[]): void {
  switch (event.kind) {
    case "press":
      if (s.step.kind !== "idle") {
        if (s.queued) {
          out.push({ kind: "settled", ticket: s.queued.ticket, ok: false });
        }
        s.queued = { place: event.place, ticket: event.ticket };
        return;
      }
      s.dirty = event.dirty;
      if (isBound(s, event.place)) {
        out.push({ kind: "settled", ticket: event.ticket, ok: true });
        return;
      }
      start(s, { kind: "open", place: event.place, ticket: event.ticket }, out);
      return;
    case "make":
    case "cloud-save":
      if (s.step.kind !== "idle") {
        out.push({ kind: "refused", ticket: event.ticket });
        return;
      }
      if (event.kind === "make") {
        s.dirty = event.dirty;
        start(s, { kind: "make", ticket: event.ticket }, out);
      } else {
        start(s, { kind: "cloud-save", id: event.id, ticket: event.ticket }, out);
      }
      return;
    case "made":
      if (s.step.kind === "making") {
        toOpen(s, { id: event.id, path: event.path }, s.step.ticket, out);
      }
      return;
    case "stored":
      if (s.step.kind === "storing") {
        toOpen(s, { id: s.step.id, path: event.path }, s.step.ticket, out);
      }
      return;
    case "make-failed":
    case "store-failed":
      if ((event.kind === "make-failed" && s.step.kind === "making") || (event.kind === "store-failed" && s.step.kind === "storing")) {
        out.push({ kind: "settled", ticket: s.step.ticket, ok: false });
        s.step = { kind: "idle" };
        runQueued(s, out);
      }
      return;
    case "answer":
      if (s.step.kind !== "asking") {
        return;
      }
      if (event.how === "cancel") {
        out.push({ kind: "settled", ticket: ticketOf(s.step.target), ok: false });
        s.step = { kind: "idle" };
        runQueued(s, out);
        return;
      }
      s.answered = { project: s.project, how: event.how };
      if (event.how === "save") {
        s.dirty = false;
      }
      proceed(s, s.step.target, out);
      return;
    case "save-started":
      s.saving = true;
      return;
    case "save-done":
      s.saving = false;
      if (event.ok) {
        s.dirty = false;
      }
      if (s.step.kind === "before-ask") {
        start(s, s.step.target, out);
      } else if (s.step.kind === "opening") {
        tryOpen(s, out);
      }
      return;
    case "dirtied":
      s.dirty = true;
      return;
    case "opened":
      if (s.step.kind !== "opening" || !s.step.started) {
        return;
      }
      s.bound = { id: event.place.id, path: event.place.path };
      s.project += 1;
      s.dirty = false;
      s.answered = null;
      out.push({ kind: "bind", place: s.bound }, { kind: "settled", ticket: s.step.ticket, ok: true });
      s.step = { kind: "idle" };
      runQueued(s, out);
      return;
    case "open-failed":
      if (s.step.kind !== "opening" || !s.step.started) {
        return;
      }
      if (event.released) {
        s.bound = null;
        s.project += 1;
        s.dirty = false;
        s.answered = null;
      }
      out.push({ kind: "settled", ticket: s.step.ticket, ok: false });
      s.step = { kind: "idle" };
      runQueued(s, out);
      return;
    case "closed":
      if (s.step.kind === "idle" || s.step.kind === "asking" || s.step.kind === "before-ask") {
        s.bound = null;
        s.project += 1;
        s.dirty = false;
        s.answered = null;
      }
      return;
    case "reload":
      Object.assign(s, initialSwitch());
      return;
  }
}

/** A switch starts: Save to cloud makes the project the cloud document (no question); otherwise a
 * save in flight is waited for, and a dirty project not answered for is asked about once. */
function start(s: SwitchState, target: Target, out: Effect[]): void {
  if (target.kind === "cloud-save") {
    s.answered = { project: s.project, how: "cloud" };
    s.step = { kind: "storing", id: target.id, ticket: target.ticket };
    out.push({ kind: "store", id: target.id, ticket: target.ticket });
    return;
  }
  if (s.saving) {
    s.step = { kind: "before-ask", target };
    return;
  }
  if (s.dirty && s.answered?.project !== s.project) {
    s.step = { kind: "asking", target };
    out.push({ kind: "ask", ticket: target.ticket });
    return;
  }
  proceed(s, target, out);
}

function proceed(s: SwitchState, target: Target, out: Effect[]): void {
  if (target.kind === "make") {
    s.step = { kind: "making", ticket: target.ticket };
    out.push({ kind: "make", ticket: target.ticket });
  } else if (target.kind === "open") {
    toOpen(s, target.place, target.ticket, out);
  } else {
    start(s, target, out);
  }
}

function toOpen(s: SwitchState, place: Place, ticket: number, out: Effect[]): void {
  s.step = { kind: "opening", place, ticket, started: false, resaved: false };
  tryOpen(s, out);
}

/** The open goes out once no save is in flight; a project answered "Save" that changed since is
 * saved once more first **(Proposal)**, so nothing typed during a making is lost. */
function tryOpen(s: SwitchState, out: Effect[]): void {
  const step = s.step;
  if (step.kind !== "opening" || step.started || s.saving) {
    return;
  }
  if (s.dirty && s.answered?.project === s.project && s.answered.how === "save" && !step.resaved) {
    s.step = { ...step, resaved: true };
    out.push({ kind: "save" });
    return;
  }
  s.step = { ...step, started: true };
  out.push({ kind: "open", place: step.place, ticket: step.ticket, release: s.bound !== null });
}

function runQueued(s: SwitchState, out: Effect[]): void {
  const queued = s.queued;
  if (!queued || s.step.kind !== "idle") {
    return;
  }
  s.queued = null;
  if (isBound(s, queued.place)) {
    out.push({ kind: "settled", ticket: queued.ticket, ok: true });
    return;
  }
  start(s, { kind: "open", place: queued.place, ticket: queued.ticket }, out);
}

/** Whether a later press waits behind the switch that runs: an open that waits for its workspace
 * to arrive gives way to it (c1 fix round 9, N39). */
export function pressWaiting(state: SwitchState): boolean {
  return state.queued !== null;
}

/** What the page shows: the list selects and the header names the bound workspace, the one whose
 * link the editor's session holds; `switching` while a switch runs. */
export function switchView(state: SwitchState): { selected: string; header: string; switching: boolean } {
  const id = state.bound?.id ?? "";
  return { selected: id, header: id, switching: state.step.kind !== "idle" };
}
