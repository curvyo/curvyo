// Who holds a synced workspace on this page (`specs/yccg-cloud` c1 fix round 12, UX passes 8 to 10
// N39, N40 and N47; architect review 4 question 2): one place for the row press, the recent list,
// the arrival, the background runners and the start-up, in the browser and on the desktop. A
// workspace has at most one holder: the editor, from the moment its folder opened, or a background
// runner. A workspace that is synced, or that a runner holds, starts or announces, never opens as a
// local one ([`openStep`]). Pure and free of imports so the node tests run it.

/** A background holder of a workspace's link (`BackgroundWorkspace`). */
export interface Runner {
  /** Resolves once its join is written into the files, or once `goOn` says no (R3b). */
  joinSettled(goOn: () => boolean): Promise<void>;
  /** Writes the marker, closes the socket and gives the link out; `null` when it held none. */
  handOff(): Promise<unknown>;
}

/** The holders of this page's workspaces, by workspace id (hex). */
export class WorkspaceHolders<R extends Runner> {
  private editorId = "";
  /** Runners announced before their folder exists, until each started or was given up. */
  private readonly announced = new Map<string, Set<Promise<void>>>();
  private readonly starting = new Map<string, Promise<R | null>>();
  /** Workspaces whose runner is handing its link to the editor. */
  private readonly handing = new Set<string>();
  /** The running background holders. */
  readonly runners = new Map<string, R>();

  /** The workspace the editor holds, "" when none. */
  get editor(): string {
    return this.editorId;
  }

  /** The folder of `id` opened in the editor ("": closed): no runner starts for it from now on,
   * and one that runs gives its link up ([`claim`]). */
  editorOpens(id: string): void {
    this.editorId = id;
  }

  /** Whether a runner holds `id`, starts for it, is announced or hands it over. */
  held(id: string): boolean {
    return this.announced.has(id) || this.starting.has(id) || this.runners.has(id) || this.handing.has(id);
  }

  /** Workspace `id` arrives or starts: its folder may open before its runner runs. The returned
   * function ends the announcement (the runner started, or the attempt ended). */
  announce(id: string): () => void {
    let resolve: () => void = () => undefined;
    const pending = new Promise<void>((done) => {
      resolve = done;
    });
    const all = this.announced.get(id) ?? new Set();
    this.announced.set(id, all.add(pending));
    return () => {
      all.delete(pending);
      if (all.size === 0 && this.announced.get(id) === all) {
        this.announced.delete(id);
      }
      resolve();
    };
  }

  /** Runs `make` for a runner of `id`; `null` when it made none or `id` has its holder already. The
   * editor's workspace gets one only when it was announced before the folder opened, or when the
   * editor asks for it itself (`forEditor`): both are handed over by [`claim`]. */
  async start(id: string, make: () => Promise<R | null>, forEditor = false): Promise<R | null> {
    const pending = this.starting.get(id);
    if (pending) {
      await pending.catch(() => null);
      return this.runners.get(id) ?? null;
    }
    const editors = this.editorId === id && !forEditor && !this.announced.has(id);
    if (editors || this.runners.has(id) || this.handing.has(id)) {
      return null;
    }
    const started = make();
    this.starting.set(id, started);
    try {
      const runner = await started;
      if (runner) {
        this.runners.set(id, runner);
      }
      return runner;
    } finally {
      this.starting.delete(id);
    }
  }

  /** The editor takes `id` over: what is announced, starts or joins ends first, then the runner
   * hands its link to `take`, and until that is done nothing else starts for `id`. Whether there
   * was a link. `goOn` says whether the editor still wants it; `take` puts a link nobody wants
   * any more back into the background. */
  async claim(id: string, goOn: () => boolean, take: (link: unknown) => Promise<void>): Promise<boolean> {
    await Promise.all(this.announced.get(id) ?? []);
    await this.starting.get(id)?.catch(() => null);
    await this.runners.get(id)?.joinSettled(goOn);
    const runner = this.runners.get(id);
    if (!runner || !goOn()) {
      return false;
    }
    this.handing.add(id);
    try {
      const link = await runner.handOff();
      if (!link) {
        return false;
      }
      await take(link);
      return true;
    } finally {
      this.handing.delete(id);
    }
  }
}

/** What an opened folder shows of the workspace it holds. */
export interface OpenedFolder {
  /** The workspace's id, as the host answered the open. */
  id: string;
  /** The room its marker names, `null` when it holds no marker. */
  room: string | null;
  /** The marker holds everything a resume needs. */
  complete: boolean;
  /** A browser's store holds each workspace under its room's id, so another room's marker there is
   * a mistake (c1 UX pass 5, N20). */
  store: boolean;
  /** A runner holds it, starts for it, or is announced ([`WorkspaceHolders.held`]). */
  held: boolean;
  /** My devices list it switched on, this device keeps it, and its share did not end. */
  synced: boolean;
}

/** How the editor gets the link of the folder it opened: `claim` it from the runner, `resume` it
 * from the marker, `arrive` anew as a member (no marker, or one that cannot resume), or none: a
 * `local` workspace, which nothing on this device syncs. */
export function openStep(folder: OpenedFolder): "claim" | "resume" | "arrive" | "local" {
  if (folder.held) {
    return "claim";
  }
  if (folder.room !== null) {
    const usable = folder.complete && folder.room === folder.id;
    return usable || !folder.store ? "resume" : "arrive";
  }
  return folder.synced ? "arrive" : "local";
}

/** How long a cloud row press waits for the workspace's arrival at most; nothing opens after it
 * **(Proposal)**. */
export const ARRIVAL_WAIT_MS = 60_000;
/** How often the marker is looked for meanwhile. */
export const ARRIVAL_STEP_MS = 250;

export interface ArrivalWaitDeps {
  /** Whether the workspace's folder holds its marker (or the ended record of a share that ended). */
  ready: () => Promise<boolean>;
  /** A later press wants another place: this one gives way. */
  superseded: () => boolean;
  sleep: (ms: number) => Promise<void>;
  now: () => number;
}

/** Waits until the folder of a workspace that still arrives here holds its documents, so the press
 * can open one (c1 fix round 9, N39): `ready`, `superseded` by a later press, or `timeout` after
 * `limitMs`. */
export async function waitForArrival(
  deps: ArrivalWaitDeps,
  limitMs = ARRIVAL_WAIT_MS,
  stepMs = ARRIVAL_STEP_MS,
): Promise<"ready" | "superseded" | "timeout"> {
  const until = deps.now() + limitMs;
  for (;;) {
    if (deps.superseded()) {
      return "superseded";
    }
    if (await deps.ready()) {
      return deps.superseded() ? "superseded" : "ready";
    }
    if (deps.now() >= until) {
      return "timeout";
    }
    await deps.sleep(stepMs);
  }
}
