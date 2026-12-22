// The return of a fresh sign-in (`specs/yccg-cloud/ux-notes.md` 17.7, 19.3): its fragment is read
// once per page load, waits for the account's answer and for what group this browser holds, opens
// the Share tab, and is handed once to the hook that owns the act. The fragments are
// `lib/freshActs.ts`.

import { useEffect, useRef } from "react";

import type { AccountApi, AccountView } from "@/hooks/useAccount";
import { withoutFragment } from "@/lib/account";
import type { DevicesApi } from "@/lib/devicesApi";
import { type Act, type ActReturn, readActReturn } from "@/lib/freshActs";
import { returnRecheckDue, returnRecheckWaitMs } from "@/lib/returnRecheck";

// A second mount of a hook (React's strict mode) sees the same answer, not an emptied address,
// until the return was dealt with.
let pendingReturn: ActReturn | null | undefined;
function peekReturn(acts: readonly Act[]): ActReturn | null {
  if (pendingReturn === undefined) {
    const hash = typeof window === "undefined" ? "" : window.location.hash;
    pendingReturn = readActReturn(hash);
    if (pendingReturn !== null) {
      try {
        window.history.replaceState(null, "", withoutFragment(window.location));
      } catch {
        // an address that cannot be rewritten stays; the next load reads it again, harmlessly
      }
    }
  }
  return pendingReturn !== null && acts.includes(pendingReturn.act) ? pendingReturn : null;
}

/** Whether the page was opened by the `done` return of `act`: the hold ("Starting...") begins with
 * the first render, so no render shows the half-made state before the page asked the cloud. */
export function returnedDone(act: Act): boolean {
  return peekReturn([act])?.outcome === "done";
}

/** Hands the return of one of `acts` to `deal`, once per page load. */
export function useActReturn(deps: {
  acts: readonly Act[];
  account: AccountApi;
  devices: DevicesApi | undefined;
  /** Shows the Share tab; `true` once it is shown. */
  reveal: () => boolean;
  deal: (back: ActReturn, view: AccountView) => void;
}): void {
  const { acts, account, devices, reveal } = deps;
  const latest = useRef(deps);
  useEffect(() => {
    latest.current = deps;
  });
  const revealing = useRef(false);
  const view = account.view;
  const known = devices?.groupKnown === true;
  // Signed in, the return waits until the account said what it holds and this browser's group is known.
  const answered = view !== null && (!view.me.signedIn || view.linkedGroup !== undefined);
  const ready = answered && (view?.me.signedIn !== true || known);
  useEffect(() => {
    const back = peekReturn(latest.current.acts);
    if (back === null || view === null || !ready) {
      return;
    }
    // The return was dealt with: a second look finds none.
    pendingReturn = null;
    revealing.current = true;
    // After the render that found the return: its line and focus are state of their own.
    queueMicrotask(() => latest.current.deal(back, view));
    // The Share tab opens, retried until the editor session can press it: nothing else renders
    // the panel again when it only becomes ready (UX review b4b minor 10).
    const retry = window.setInterval(() => {
      if (!revealing.current || latest.current.reveal()) {
        revealing.current = false;
        window.clearInterval(retry);
      }
    }, 200);
    window.setTimeout(() => window.clearInterval(retry), 30_000);
  }, [view, ready]);

  // A return that waits for the account's answer: the check is asked again, with a growing wait,
  // until the return was dealt with (UX review b4b third pass, M3). Not only the Share tab asks.
  const answeredRef = useRef(answered);
  useEffect(() => {
    answeredRef.current = answered;
  });
  const { check } = account;
  const key = acts.join(",");
  useEffect(() => {
    const mine = key.split(",") as Act[];
    let attempts = 0;
    let timer = 0;
    const tick = () => {
      if (peekReturn(mine) === null) {
        return;
      }
      if (returnRecheckDue(true, answeredRef.current)) {
        check();
      }
      timer = window.setTimeout(tick, returnRecheckWaitMs(attempts));
      attempts += 1;
    };
    if (peekReturn(mine) !== null) {
      timer = window.setTimeout(tick, returnRecheckWaitMs(0));
    }
    return () => window.clearTimeout(timer);
  }, [check, key]);

  // A return needs the Share tab; the call is repeated after each render until it is shown.
  useEffect(() => {
    if (revealing.current && reveal()) {
      revealing.current = false;
    }
  });
}
