// An open outside the workspace switch (the desktop's picker and recent list,
// `specs/yccg-cloud` c1 fix round 8, architect review 3 R4): the writes queued for the workspace
// that was open stop, and a save in flight ends, before the host's open workspace moves, whatever
// the host answers. Pure and free of imports so the node tests run it.

/** What an open outside the switch needs. */
export interface OpenOutsideSteps<A> {
  /** Lets the open workspace go: its queued writes stop; the answer ends it. */
  leave: () => () => void;
  /** Waits for a save in flight and holds the gate; the answer releases it. */
  hold: () => Promise<() => void>;
  /** Asks the host to open (it moves the host's open workspace). */
  ask: () => Promise<A>;
  /** The answer when `hold` or `ask` failed. */
  failed: A;
  /** Takes the answer while the open workspace is let go and the gate held. */
  adopt: (answer: A) => Promise<void>;
}

/** Runs one open outside the switch; the host's answer. */
export async function openOutside<A>(steps: OpenOutsideSteps<A>): Promise<A> {
  const left = steps.leave();
  let release = () => undefined as void;
  let answer: A;
  try {
    release = await steps.hold();
    answer = await steps.ask();
  } catch {
    answer = steps.failed;
  }
  try {
    await steps.adopt(answer);
  } finally {
    left();
    release();
  }
  return answer;
}
