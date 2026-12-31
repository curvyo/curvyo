// The one reading of this computer's connector (`specs/0177` UX review 3): however many forms and
// rows show it, the host is asked once at a time and all of them show the same answer. No React and
// no `@/` import, so the tests load it without a bundler.
import type { LocalView } from "./connectorLaunch.ts";

/** An answer younger than this serves the next poll too: the pollers do not tick together. */
const FRESH_MS = 1000;

export interface LocalStatusStore {
  /** The last answer, `null` before the first. */
  get: () => LocalView | null;
  subscribe: (listener: () => void) => () => void;
  /** A poll: joins a question that is on its way and takes a fresh answer as it is. */
  read: () => Promise<LocalView | null>;
  /** After a change: an answer to a question asked from now on. */
  readAgain: () => Promise<LocalView | null>;
  /** The answer of a Start or Stop; an older question's answer no longer counts. */
  put: (view: LocalView) => void;
}

export function createLocalStatus(ask: () => Promise<LocalView>, now: () => number = Date.now): LocalStatusStore {
  let last: LocalView | null = null;
  let heardAt = Number.NEGATIVE_INFINITY;
  let turn = 0;
  let flying: Promise<LocalView | null> | null = null;
  const listeners = new Set<() => void>();
  const take = (view: LocalView) => {
    last = view;
    heardAt = now();
    listeners.forEach((listener) => listener());
  };
  const question = () => {
    const mine = turn;
    flying ??= ask()
      .then((view) => {
        if (mine === turn) take(view);
      })
      .catch(() => undefined)
      .then(() => {
        flying = null;
        return last;
      });
    return flying;
  };
  return {
    get: () => last,
    subscribe(listener) {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    read: () => (flying === null && now() - heardAt < FRESH_MS ? Promise.resolve(last) : question()),
    async readAgain() {
      if (flying !== null) await flying;
      return question();
    },
    put(view) {
      turn += 1;
      take(view);
    },
  };
}
