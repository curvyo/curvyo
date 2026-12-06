// One animation-frame loop for every overlay that mirrors the session (page frames, labels,
// presence, bars): a read runs only when the session changed, so an idle editor does not walk the
// document sixty times a second.

import { FRAME_FLAGS, FRAME_GENERATION, FRAME_SUBMITTED, FRAME_SYNC_LINK, frameView } from "./frameState.ts";

/** The scheduler the loop uses: `requestAnimationFrame` and its cancel in the app. */
export interface FrameScheduler {
  request: (run: () => void) => number;
  cancel: (handle: number) => void;
}

/** What the loop needs of a session: the render loop's one cheap call per frame. */
export interface StateSource {
  frame_state(): ArrayLike<number>;
}

const animationFrames: FrameScheduler = {
  request: (run) => window.requestAnimationFrame(run),
  cancel: (handle) => window.cancelAnimationFrame(handle),
};

interface Watcher {
  getSession: () => StateSource | null;
  read: (session: never) => void;
  seen: { session: StateSource | null; key: string } | null;
}

/**
 * The watch loop on `frames`. `watch(getSession, read)` calls `read` with the session on the first
 * frame, and after that only in a frame where the session's generation (`frame_state`: every
 * mutable host call bumps it), its view (origin, scale), the frames it submitted (a canvas resize)
 * or the session itself (New, Open) changed, or every frame while the
 * session has a sync link (a peer's presence arrives without a change of the document). A `read`
 * keeps its own "same text, no state" comparison. Returns the stop function.
 */
export function createSessionWatch(frames: FrameScheduler) {
  const watchers = new Set<Watcher>();
  let handle: number | null = null;

  const run = () => {
    handle = null;
    // One `frame_state` per session and frame, whatever the number of watchers.
    const states = new Map<StateSource, ArrayLike<number>>();
    for (const watcher of [...watchers]) {
      if (!watchers.has(watcher)) continue;
      const session = watcher.getSession();
      let key = "";
      let linked = false;
      if (session) {
        let state = states.get(session);
        if (!state) {
          state = session.frame_state();
          states.set(session, state);
        }
        // Pan and zoom move the view without a document change, and a canvas resize submits a
        // frame without one: all three decide where overlays sit on the screen.
        key = `${state[FRAME_GENERATION]};${frameView(state)};${state[FRAME_SUBMITTED]}`;
        linked = (state[FRAME_FLAGS] & FRAME_SYNC_LINK) !== 0;
      }
      const seen = watcher.seen;
      if (!linked && seen && seen.session === session && seen.key === key) continue;
      watcher.seen = { session, key };
      try {
        (watcher.read as (session: StateSource | null) => void)(session);
      } catch (error) {
        // One broken overlay must not stop the others; the error still reaches the console.
        setTimeout(() => {
          throw error;
        });
      }
    }
    if (watchers.size > 0) handle = frames.request(run);
  };

  function watch<S extends StateSource>(getSession: () => S | null, read: (session: S | null) => void): () => void {
    const watcher: Watcher = { getSession, read: read as (session: never) => void, seen: null };
    watchers.add(watcher);
    handle ??= frames.request(run);
    return () => {
      watchers.delete(watcher);
      if (watchers.size === 0 && handle !== null) {
        frames.cancel(handle);
        handle = null;
      }
    };
  }

  return { watch };
}

/** The app's loop, on `requestAnimationFrame`. */
export const { watch: watchSession } = createSessionWatch(animationFrames);
