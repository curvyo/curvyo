// The founding of this browser's own device group as the page shows it (`specs/yccg-cloud`
// ux-notes 17.7): the group, its `Link` to the account, the hold ("Starting...") until the account's
// answer names it, and what takes the focus then. The rules are `lib/founding.ts`; the group itself
// is `useDevices`' `startGroup`.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi } from "@/hooks/useAccount";
import type { DevicesApi } from "@/lib/devicesApi";
import { FOUND_MS, focusAfterFounding, foundingLinked, linkedByFounding } from "@/lib/founding";
import { notStartedText, startOverTexts } from "@/lib/startOverText";

export interface FoundingApi {
  /** The hold: the founding runs, or the page was opened by its return. */
  starting: boolean;
  /** A founding of this page ended without a started group: the button is the retry. */
  founded: boolean;
  /** Why the new group could not be started, or `""`. */
  notStarted: string;
  /** The hidden announcement ("Starting..."). */
  status: string;
  setStatus: (text: string) => void;
  /** Ends a hold no founding followed. */
  release: () => void;
  found: () => void;
}

function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** Focuses `selector` once it is on the page (the group's own block appears with its first render). */
async function focusWhenThere(selector: string): Promise<void> {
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

/** `began`: whether the page opened with the hold already on (the return of a fresh sign-in). */
export function useFounding(
  account: AccountApi,
  devices: DevicesApi | undefined,
  founding: MutableRefObject<boolean>,
  began: () => boolean,
): FoundingApi {
  const [starting, setStarting] = useState(began);
  const [founded, setFounded] = useState(false);
  const [notStarted, setNotStarted] = useState("");
  const [status, setStatus] = useState("");
  const running = useRef(false);
  // What to focus once the founding's hold is over (the group's own blocks are on the page again).
  const focusAfter = useRef("");
  // The latest of what the async founding reads after its awaits.
  const latest = useRef({ devices, account });
  useEffect(() => {
    latest.current = { devices, account };
  });
  useEffect(() => {
    if (!starting && focusAfter.current !== "") {
      const selector = focusAfter.current;
      focusAfter.current = "";
      void focusWhenThere(selector);
    }
  }, [starting]);

  const found = useCallback(() => {
    if (running.current) {
      return;
    }
    // Another tab runs this browser's device: no group is founded here (criterion 39).
    if (latest.current.devices !== undefined && latest.current.devices.deviceTab !== "mine") {
      setStarting(false);
      return;
    }
    running.current = true;
    founding.current = true;
    setStarting(true);
    setNotStarted("");
    setStatus(startOverTexts().starting);
    void (async () => {
      try {
        const found = await latest.current.devices?.startGroup();
        if (found === undefined || found.kind === "has-group") {
          return;
        }
        if (found.kind === "failed") {
          setFounded(true);
          setNotStarted(notStartedText(found.reason));
          focusAfter.current = focusAfterFounding({ kind: "failed" });
          return;
        }
        // The keys are stored: only now the group is linked as the account's current one.
        const before = latest.current.devices?.linkOutcome?.id ?? 0;
        if ((latest.current.devices?.linkGroup() ?? "ended") !== "") {
          return;
        }
        for (const began = Date.now(); Date.now() - began < FOUND_MS; await sleep(100)) {
          const outcome = latest.current.devices?.linkOutcome;
          if (outcome && outcome.id > before) {
            if (linkedByFounding(outcome.word)) {
              latest.current.account.check();
              // The hold lasts until the account's answer names the group, so the button of state
              // S cannot flash back while `linked_group` is still `null`.
              for (const asked = Date.now(); !foundingLinked(latest.current.account.view?.linkedGroup, Date.now() - asked); await sleep(100)) {
                // waiting for the account's own answer
              }
            }
            // Any other word: the browser is in its new group; the Link row shows its refusal and
            // takes the focus (`useLinkAccount` reads the word as the founding's).
            focusAfter.current = focusAfterFounding({ kind: "linked", word: outcome.word });
            return;
          }
        }
      } finally {
        running.current = false;
        founding.current = false;
        setStarting(false);
        setStatus("");
      }
    })();
  }, [founding]);

  const release = useCallback(() => setStarting(false), []);

  return { starting, founded, notStarted, status, setStatus, release, found };
}
