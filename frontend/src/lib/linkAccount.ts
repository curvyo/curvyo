// Link to my account in the Account block (`specs/yccg-cloud/ux-notes.md` 15.2, criterion 30):
// when the row shows, its states from the press to the relay's answer, and what each answer
// leaves on screen. No words are here: every text is `curvyo-ui-core::account_text`'s. Pure, so
// `tests/linkAccount.test.ts` covers it without a bundler.

/** The most the relay has to answer a `Link` before the row says so (ms). */
export const LINK_ANSWER_MS = 30_000;
/** Link ignores presses for this long after the confirm opened (the Inline confirm's guard). */
export const LINK_GUARD_MS = 400;

/** idle: the button; confirm: the Inline confirm; linking: "Linking...". */
export type LinkPhase = "idle" | "confirm" | "linking";

/** The alert under the row: the two words of the relay's refusal, its store failure, and the
 * two ways no answer comes. The alert stays until the next press or a reload. */
export type LinkAlert = "linked-room" | "linked-account" | "store" | "timeout" | "not-connected";

export interface LinkState {
  phase: LinkPhase;
  alert: LinkAlert | null;
  /** When the request went out (ms); `null` while none waits. */
  asked: number | null;
  /** The answer that settled the link, until the host has used it: `done` once. */
  settled: boolean;
}

export const IDLE_LINK: LinkState = { phase: "idle", alert: null, asked: null, settled: false };

/** What decides whether the row shows. */
export interface LinkFacts {
  signedIn: boolean;
  /** The desktop app has no Link (it cannot sign in, ux-notes 15.3). */
  desktop: boolean;
  /** This device's group room (hex), `""` while it is in none. */
  groupRoom: string;
  /** The account's linked group room from `GET /api/account`: `null` none, `undefined` unknown. */
  linkedGroup: string | null | undefined;
}

/** Whether this device's group is the account's linked group: the word "Linked" shows. */
export function isLinked(facts: LinkFacts): boolean {
  return facts.signedIn && facts.groupRoom !== "" && facts.linkedGroup === facts.groupRoom;
}

/** Whether the Link row shows: a signed-in browser in a device group that is not the account's
 * linked group. Not on the desktop, not without a group, not before the cloud answered. */
export function linkShown(facts: LinkFacts): boolean {
  return facts.signedIn && !facts.desktop && facts.groupRoom !== "" && facts.linkedGroup !== undefined && !isLinked(facts);
}

/** The press on the button: the confirm opens (a previous alert goes). */
export function openLink(state: LinkState): LinkState {
  return state.phase === "linking" ? state : { phase: "confirm", alert: null, asked: null, settled: false };
}

/** Cancel or Escape. */
export function cancelLink(state: LinkState): LinkState {
  return state.phase === "linking" ? state : { ...IDLE_LINK, alert: state.alert };
}

/** Whether Link in the confirm acts: not within the guard time of its opening. */
export function linkGuardPassed(openedAt: number, now: number): boolean {
  return now - openedAt >= LINK_GUARD_MS;
}

/** What `link_to_account` of the group answered: `""` it was asked; `not-admin` the button was
 * greyed and nothing changes; any other word is a group that cannot be linked now. */
export function afterAsk(answer: string, online: boolean, now: number): LinkState {
  if (!online) {
    return { phase: "idle", alert: "not-connected", asked: null, settled: false };
  }
  if (answer === "") {
    return { phase: "linking", alert: null, asked: now, settled: false };
  }
  return answer === "not-admin" ? { ...IDLE_LINK } : { phase: "idle", alert: "not-connected", asked: null, settled: false };
}

/** The relay's answer to the `Link` (the word of `take_link_outcome`). `done` settles the link;
 * the others show their alert. An empty word is no answer. */
export function onLinkOutcome(state: LinkState, word: string): LinkState {
  if (state.phase !== "linking") {
    return state;
  }
  switch (word) {
    case "done":
      return { phase: "idle", alert: null, asked: null, settled: true };
    case "linked-room":
    case "linked-account":
    case "store":
      return { phase: "idle", alert: word, asked: null, settled: false };
    default:
      return state;
  }
}

/** Time passed: an answer that does not come in `LINK_ANSWER_MS` says so. */
export function onLinkTick(state: LinkState, now: number): LinkState {
  if (state.phase === "linking" && state.asked !== null && now - state.asked >= LINK_ANSWER_MS) {
    return { phase: "idle", alert: "timeout", asked: null, settled: false };
  }
  return state;
}

/** Whether an alert offers Try again: the two that are the cloud's own "no" do not. */
export function offersTryAgain(alert: LinkAlert): boolean {
  return alert === "store" || alert === "timeout" || alert === "not-connected";
}
