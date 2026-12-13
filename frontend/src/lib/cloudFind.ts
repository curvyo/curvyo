// "Connect to a Curvyo cloud" (`specs/yccg-cloud` criterion 5, ux-notes 6.1): the rows of the
// clouds the host found, the one status line, and the confirm as a sequence. No React, no `@/`
// import and no wasm import, so the tests load it without a bundler; the transport rule and the
// fixed words (`curvyo-ui-core`'s `cloud_find_text`) come in as arguments.

import { cutMiddle } from "./cutMiddle.ts";

/** The longest address a row shows before it is cut in the middle (the port stays visible). */
export const ROW_ADDRESS_MAX = 32;

/** One cloud the host found: its name and the public URL it announced, as announced. */
export interface FoundCloud {
  name: string;
  url: string;
}

/** `Found` of the host: what the search has found so far. */
export interface CloudFound {
  available: boolean;
  reason: string | null;
  searching: boolean;
  entries: FoundCloud[];
}

/** The fixed words, from Rust (`cloud_find_texts_json`). */
export interface FindTexts {
  button: string;
  list: string;
  searching: string;
  noneFound: string;
  unavailable: string;
  cancel: string;
  connect: string;
  connecting: string;
  plainRow: string;
  plainRowShort: string;
}

/** The transport rule and the shown form, as the wasm module answers them. */
export interface FindRule {
  /** `normalize_server_address`: the normal form (`wss://host:443`), "" when not an address. */
  normalize: (text: string) => string;
  /** `check_server_address`: the refusal text, "" when the address may be dialled. */
  refusal: (address: string) => string;
  /** `server_shown`: "cloud.lan". */
  shown: (address: string) => string;
}

export interface CloudRow {
  id: string;
  name: string;
  /** The shown form of the announced address, e.g. `cloud.lan`. */
  address: string;
  /** The announced `url` is not an `https` address the rule accepts: shown, never picked. */
  disabled: boolean;
  /** The second line: the address cut in the middle, or "Not encrypted" for a disabled row. */
  second: string;
  /** The whole second line for the tooltip and the accessible name: the full address, or T1. */
  full: string;
}

/** Whether an announced `url` may be connected to: `https`, and the rule accepts it. Loopback
 * `http` passes the rule but is refused here: another computer announcing `localhost` means
 * nothing, and discovery only ever offers `https`. */
export function usable(url: string, rule: FindRule): boolean {
  if (!/^https:\/\//i.test(url.trim())) {
    return false;
  }
  const address = rule.normalize(url);
  return address !== "" && rule.refusal(address) === "";
}

/** The rows in the order the host gave them (it sorts by name, then URL); none while unavailable. */
export function rowsOf(found: CloudFound | null, rule: FindRule, texts: FindTexts): CloudRow[] {
  if (found === null || !found.available) {
    return [];
  }
  return found.entries.map((entry) => {
    const ok = usable(entry.url, rule);
    const address = ok ? rule.shown(rule.normalize(entry.url)) : entry.url;
    return {
      id: `${entry.url}|${entry.name}`,
      name: entry.name,
      address,
      disabled: !ok,
      second: ok ? cutMiddle(address, ROW_ADDRESS_MAX) : texts.plainRowShort,
      full: ok ? address : texts.plainRow,
    };
  });
}

/** The one muted line under the list; `undefined` when there are rows. `retry` is whether Try
 * again stands beside it ("No clouds found."). */
export function noteOf(found: CloudFound | null, texts: FindTexts): { text: string; retry: boolean } | undefined {
  if (found === null) {
    return { text: texts.searching, retry: false };
  }
  if (!found.available) {
    return { text: texts.unavailable, retry: false };
  }
  if (found.entries.length > 0) {
    return undefined;
  }
  return found.searching ? { text: texts.searching, retry: false } : { text: texts.noneFound, retry: true };
}

/** The entry a row stands for, or `null` for a row that does not exist or cannot be picked. */
export function pickable(found: CloudFound | null, id: string, rule: FindRule): FoundCloud | null {
  const entry = found?.entries.find((e) => `${e.url}|${e.name}` === id);
  return entry !== undefined && usable(entry.url, rule) ? entry : null;
}

/** How the host's confirm ended (`cloud_confirm`). */
export type Confirmed =
  | { kind: "ok"; url: string; takenOver: boolean }
  | { kind: "plain" }
  | { kind: "unreachable" }
  | { kind: "notACloud" };

/** What the confirm form does next. */
export type ConnectOutcome =
  /** Set the Server field to `address`; `note` is the line under the field ("" when none). */
  | { kind: "connected"; address: string; note: string }
  /** The confirm stays and shows `text`; `retry` offers Try again. */
  | { kind: "failed"; text: string; retry: boolean };

/** The words of the sentences that name an address. */
export interface ConnectWords {
  cannotReach: (shown: string) => string;
  notACloud: (shown: string) => string;
  elsewhere: (shown: string) => string;
}

/** Runs one confirm. The rule is checked here first and the host's `confirm` is never asked for an
 * address that is not `https` (the host checks it again before any request). */
export async function connect(
  entry: FoundCloud,
  deps: { rule: FindRule; words: ConnectWords; confirm: (url: string) => Promise<Confirmed> },
): Promise<ConnectOutcome> {
  const { rule, words } = deps;
  const own = usable(entry.url, rule) ? rule.normalize(entry.url) : "";
  if (own === "") {
    return { kind: "failed", text: words.cannotReach(entry.url), retry: false };
  }
  const shown = rule.shown(own);
  let answer: Confirmed;
  try {
    answer = await deps.confirm(entry.url);
  } catch {
    return { kind: "failed", text: words.cannotReach(shown), retry: true };
  }
  if (answer.kind === "unreachable") {
    return { kind: "failed", text: words.cannotReach(shown), retry: true };
  }
  if (answer.kind === "notACloud") {
    return { kind: "failed", text: words.notACloud(shown), retry: false };
  }
  if (answer.kind === "plain") {
    return { kind: "failed", text: words.cannotReach(shown), retry: false };
  }
  // A different address the cloud names is used only when it passes the same rule (the host
  // checked it; the page checks again before it stores anything).
  const taken = answer.takenOver && usable(answer.url, rule) ? rule.normalize(answer.url) : "";
  const address = taken !== "" ? taken : own;
  return {
    kind: "connected",
    address,
    note: taken !== "" ? words.elsewhere(rule.shown(taken)) : "",
  };
}

/** Which confirm press may still answer: Cancel, Escape, leaving and a newer press drop the older. */
export function createAttempts() {
  let current = 0;
  return {
    /** A new press; the token it returns is the one live attempt. */
    begin: () => ++current,
    /** Drops the answer of the attempt in flight, if any. */
    drop: () => {
      current += 1;
    },
    live: (token: number) => token === current,
  };
}

/** `connect`, then `settle` with the outcome only when the press is still the live one: an answer
 * that arrives after Cancel, Escape or unmounting changes nothing. */
export async function runConnect(
  entry: FoundCloud,
  deps: Parameters<typeof connect>[1],
  attempts: ReturnType<typeof createAttempts>,
  settle: (outcome: ConnectOutcome) => void,
): Promise<void> {
  const mine = attempts.begin();
  const outcome = await connect(entry, deps);
  if (attempts.live(mine)) {
    settle(outcome);
  }
}
