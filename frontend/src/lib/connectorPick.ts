// What the app does after the pick of a "not set up yet" row (`specs/crx6` criterion 24, UX notes
// 13.2 and 13.3): Test connection runs once, the focus holds on it, and Test's answer in the link
// store decides where the focus goes next. No React and no `@/` import, so the tests load it
// without a bundler.

/** What Test connection answered, read from the link store, never from how a button looks. */
export type PickAnswer =
  /** A connector in maintenance mode with its setup window open: the setup form's Name. */
  | "name"
  /** A connector that waits for a pairing code: the Code field. */
  | "code"
  /** A connector in maintenance mode whose setup window has closed: the form is read-only, the focus stays. */
  | "closed"
  /** Anything else: paired, refused, unreachable. The focus stays on Test connection. */
  | "other";

/** The part of the link store's entry that tells the answer. */
export interface StoreAnswer {
  maintenance: boolean;
  /** Seconds the setup window stays open, from the maintenance answer. */
  closesInS: number | null;
  paired: boolean;
  noStore: boolean;
  /** The kind of the last Test's failure, `null` when it did not fail. */
  readErrorKind: string | null;
}

/** The answer the store holds now; only meaningful once the pick's Test has ended. */
export function answerOf(entry: StoreAnswer): PickAnswer {
  if (entry.maintenance) return entry.closesInS !== null && entry.closesInS > 0 ? "name" : "closed";
  if (!entry.paired && !entry.noStore && entry.readErrorKind === "notPaired") return "code";
  return "other";
}

/** What the follower sees right now. */
export interface PickView {
  /** Test connection can be pressed: the group is usable, shows the picked address and nothing else is busy. */
  testReady: boolean;
  /** The store says a Test of this address is running. */
  running: boolean;
  /** The store's answer; read only after the Test ended. */
  answer: PickAnswer;
  /** The focus is still on Test connection. */
  focusOnTest: boolean;
}

/** What the follower remembers between two looks. */
export interface PickState {
  started: boolean;
  sawRunning: boolean;
}

export type PickStep = "wait" | "press" | "focusName" | "focusCode" | "stop";

export const START: PickState = { started: false, sawRunning: false };

/** The next step, and the state after it. A Test that already runs for the address is the pick's
 * own run (no second press). The focus target is tied to Test's answer in the store (the run
 * ending after it was seen), not to a retry count: a round trip can take as long as the connect
 * timeout, and an answer left over from an earlier Test is not this one. */
export function nextPickStep(state: PickState, view: PickView): [PickStep, PickState] {
  if (!state.started) {
    if (view.running) return ["wait", { started: true, sawRunning: true }];
    if (view.testReady) return ["press", { started: true, sawRunning: false }];
    return ["wait", state];
  }
  const sawRunning = state.sawRunning || view.running;
  const next = { started: true, sawRunning };
  if (!sawRunning || view.running) return ["wait", next];
  // Test answered. The focus moves only if the maker has not gone elsewhere.
  if (!view.focusOnTest) return ["stop", next];
  if (view.answer === "name") return ["focusName", next];
  if (view.answer === "code") return ["focusCode", next];
  return ["stop", next];
}
