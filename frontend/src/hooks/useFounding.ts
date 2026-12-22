// The founding of this browser's own device group as the page shows it (`specs/yccg-cloud`
// ux-notes 17.7, 19.3): the question to the cloud after a return, the group, its `Link` to the
// account, the hold ("Starting...") until the account's answer names it, and what takes the focus
// then. The rules are `lib/freshActs.ts` and `lib/founding.ts`; the group itself is `useDevices`'
// `startGroup`.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi } from "@/hooks/useAccount";
import { returnedDone } from "@/hooks/useActReturn";
import { ME_PATH, ME_TIMEOUT_MS, readMe } from "@/lib/account";
import type { DevicesApi } from "@/lib/devicesApi";
import { getText, jsonPost } from "@/lib/fetchText";
import { type AfterConfirmed, CONFIRMED_PATH, type FoundingAct, afterConfirmed, confirmedBody, readConfirmed } from "@/lib/freshActs";
import { FOUND_MS, type FoundingEnd, type NotStarted, focusAfterFounding, foundingEnd, foundingLinked, mayFound } from "@/lib/founding";
import { type Person, lastPerson, samePerson } from "@/lib/person";
import { retryStep } from "@/lib/startHere";
import { startOverTexts } from "@/lib/startOverText";

export interface FoundingApi {
  /** The hold: the founding runs, or the page was opened by its return. */
  starting: boolean;
  /** A founding of this page ended without a started group: the button is the retry. */
  founded: boolean;
  /** Why the group could not be started, or `null`. */
  notStarted: NotStarted | null;
  /** The hidden announcement ("Starting..."). */
  status: string;
  /** Ends a hold no founding followed. */
  release: () => void;
  /** Forgets the line of a founding that failed. */
  clear: () => void;
  /** After a return: asks the cloud whether this session confirmed the act, and founds only when
   * it did and the page has not read another person since. Both hear for whom it was asked; `other`
   * hears every other answer; for `retry` the line and the focus are set already. */
  ask: (other: (step: Exclude<AfterConfirmed, "found">, who: Person | null) => void, confirmed?: (who: Person | null) => void) => void;
  /** A retry within the time of the confirmation: asks the cloud who is signed in now, and founds
   * only for `who`, the person it was confirmed for. `other` hears that it is another one or none;
   * without an answer the line and the focus are set and nothing else happens. */
  again: (who: Person, other: () => void) => void;
  /** Founds without asking: Start with an empty cloud space (no confirm by decision). `false`: not
   * in this tab, or not yet (`mayFound`). */
  found: () => boolean;
}

export interface FoundingDeps {
  act: FoundingAct;
  account: AccountApi;
  devices: DevicesApi | undefined;
  /** The act whose founding runs, `null` when none does: its `Link` answer is no press of the Link row. */
  founding: MutableRefObject<FoundingAct | null>;
  /** The link was answered, or no answer came: what the act does before the hold ends. It answers
   * what to focus, `undefined` for the act's own rule (`focusAfterFounding`). */
  ended?: (end: FoundingEnd) => Promise<string | undefined>;
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** Focuses `selector` once it is on the page (the group's own block appears with its first render). */
export async function focusWhenThere(selector: string): Promise<void> {
  for (let tries = 0; tries < 30; tries += 1) {
    const target = document.querySelector<HTMLElement>(selector);
    if (target) {
      // At once: the pressed button is gone with this render, no stop on the body or elsewhere.
      target.focus();
      return;
    }
    await sleep(100);
  }
}

/** Waits until the account's answer names a group; `false` when it did not in time. */
export async function accountNamesGroup(linkedGroup: () => string | null | undefined): Promise<boolean> {
  for (const asked = Date.now(); !foundingLinked(linkedGroup(), Date.now() - asked); await sleep(100)) {
    // waiting for the account's own answer
  }
  return typeof linkedGroup() === "string";
}

export function useFounding(deps: FoundingDeps): FoundingApi {
  const { act, founding } = deps;
  const [starting, setStarting] = useState(() => returnedDone(act));
  const [founded, setFounded] = useState(false);
  const [notStarted, setNotStarted] = useState<NotStarted | null>(null);
  const [status, setStatus] = useState("");
  const running = useRef(false);
  // What to focus once the founding's hold is over (the group's own blocks are on the page again).
  const focusAfter = useRef("");
  // The latest of what the async founding reads after its awaits.
  const latest = useRef(deps);
  const person = useRef<Person | null>(null);
  useEffect(() => {
    latest.current = deps;
    person.current = lastPerson(person.current, deps.account.view?.me ?? null);
  });
  useEffect(() => {
    if (!starting && focusAfter.current !== "") {
      const selector = focusAfter.current;
      focusAfter.current = "";
      void focusWhenThere(selector);
    }
  }, [starting]);

  const hold = useCallback(() => {
    setStarting(true);
    setNotStarted(null);
    setStatus(startOverTexts().starting);
  }, []);
  const release = useCallback(() => {
    setStarting(false);
    setStatus("");
  }, []);
  const clear = useCallback(() => setNotStarted(null), []);

  const run = useCallback(async () => {
    const failed = (reason: NotStarted) => {
      setNotStarted(reason);
      focusAfter.current = focusAfterFounding({ kind: "failed" }, act);
    };
    const found = await latest.current.devices?.startGroup(act);
    if (found === undefined || found.kind === "has-group") {
      return;
    }
    if (found.kind === "failed") {
      setFounded(true);
      failed(found.reason);
      return;
    }
    const end = async (how: FoundingEnd) => {
      focusAfter.current = (await latest.current.ended?.(how)) ?? focusAfterFounding(how, act);
    };
    // The keys are stored: only now the group is linked as the account's current one.
    const before = latest.current.devices?.linkOutcome?.id ?? 0;
    if ((latest.current.devices?.linkGroup(true) ?? "ended") !== "") {
      await end({ kind: "no-answer" });
      return;
    }
    for (const began = Date.now(); Date.now() - began < FOUND_MS; await sleep(100)) {
      const outcome = latest.current.devices?.linkOutcome;
      if (outcome && outcome.id > before) {
        const what = foundingEnd(act, outcome.word);
        if (what === "linked") {
          latest.current.account.check();
          // The hold lasts until the account's answer names the group, so the button cannot flash
          // back while `linked_group` is still `null`.
          await accountNamesGroup(() => latest.current.account.view?.linkedGroup);
        } else if (what === "drop") {
          const dropped = await latest.current.devices?.dropFounded(outcome.word);
          if (dropped?.kind === "refused") {
            await end({ kind: "kept", word: outcome.word });
            return;
          }
        }
        // Any other word: the browser is in its new group; the Link row shows its refusal and
        // takes the focus (`useLinkAccount` reads the word as the founding's).
        await end({ kind: "linked", word: outcome.word });
        return;
      }
    }
    await end({ kind: "no-answer" });
  }, [act]);

  const found = useCallback(() => {
    if (running.current) {
      return true;
    }
    const { devices } = latest.current;
    if (devices === undefined || !mayFound(devices)) {
      release();
      return false;
    }
    running.current = true;
    founding.current = act;
    hold();
    void run().finally(() => {
      running.current = false;
      founding.current = null;
      release();
    });
    return true;
  }, [act, founding, hold, release, run]);

  const asking = useRef(false);
  /** Holds, asks the cloud with `look`, and founds on "found" only; `other` hears any other answer. */
  const question = useCallback(
    <T extends string>(look: () => Promise<T | "found" | "retry">, other: (step: T | "retry", who: Person | null) => void, before?: (who: Person | null) => void) => {
      if (asking.current || running.current) {
        return;
      }
      asking.current = true;
      const who = person.current;
      hold();
      void (async () => {
        const step = await look();
        asking.current = false;
        if (step === "found") {
          if (!samePerson(who, person.current)) {
            // The answer was for the person who asked; the block reads what the next one's account holds.
            release();
            latest.current.account.settleWish({ ...latest.current.account.wish, heading: true });
            latest.current.account.check();
            return;
          }
          before?.(who);
          found();
          return;
        }
        if (step === "retry") {
          setNotStarted("not-connected");
          focusAfter.current = focusAfterFounding({ kind: "failed" }, act);
        }
        release();
        other(step as T | "retry", who);
      })();
    },
    [act, found, hold, release],
  );
  const ask = useCallback<FoundingApi["ask"]>(
    (other, confirmed) => {
      const look = async () => {
        const answer = await getText(CONFIRMED_PATH, jsonPost(confirmedBody(act)), ME_TIMEOUT_MS * 2);
        return afterConfirmed(act, readConfirmed(answer.status, answer.text));
      };
      question<Exclude<AfterConfirmed, "found" | "retry">>(look, other, confirmed);
    },
    [act, question],
  );
  const again = useCallback<FoundingApi["again"]>(
    (who, other) => {
      const look = async () => {
        const answer = await getText(ME_PATH, { credentials: "same-origin" }, ME_TIMEOUT_MS);
        return retryStep(who, answer.status === 200 ? readMe(answer.text) : null);
      };
      question<"other">(look, (step) => {
        if (step === "other") {
          other();
        }
      });
    },
    [question],
  );

  return { starting, founded, notStarted, status, release, clear, ask, again, found };
}
