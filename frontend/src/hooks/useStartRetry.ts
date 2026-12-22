// What Start in this browser may do again without a new confirm (`specs/yccg-cloud` ux-notes 19.3,
// criterion 133 b): the retry belongs to the person who was signed in when it was given, and goes
// with everything kept for it once the page reads that nobody or somebody else is. The rules are
// `lib/startHere.ts`.

import { useCallback, useEffect, useMemo, useRef } from "react";

import type { Me } from "@/lib/account";
import type { Person } from "@/lib/person";
import { type Retry, keepRetry, pressStep } from "@/lib/startHere";

export interface StartRetryApi {
  /** The cloud gave no answer (`ask`) or confirmed the act just now, for `who`, the person signed in
   * when it was asked. */
  give: (kind: "ask" | "confirmed", who: Person | null) => void;
  /** The retry is over: nothing is kept for it. */
  forget: () => void;
  /** What a press does now, and for whom. */
  press: () => { step: "confirm" } | { step: "ask" | "found"; who: Person };
}

/** `me` is the person as the page read it last; `gone` runs when a retry was forgotten because
 * that is another person or none. */
export function useStartRetry(me: Me | null, gone: () => void): StartRetryApi {
  const retry = useRef<Retry>({ kind: "none" });
  const latest = useRef({ me, gone });
  useEffect(() => {
    latest.current = { me, gone };
    if (!keepRetry(retry.current, me)) {
      retry.current = { kind: "none" };
      gone();
    }
  });
  const forget = useCallback(() => {
    retry.current = { kind: "none" };
  }, []);
  const give = useCallback((kind: "ask" | "confirmed", who: Person | null) => {
    if (who === null) {
      retry.current = { kind: "none" };
      return;
    }
    retry.current = kind === "ask" ? { kind, who } : { kind, at: Date.now(), who };
  }, []);
  const press = useCallback<StartRetryApi["press"]>(() => {
    const { me: now } = latest.current;
    const kept = retry.current;
    const step = pressStep(kept, Date.now(), now?.signedIn === true ? now : null);
    return kept.kind === "none" || step === "confirm" ? { step: "confirm" } : { step, who: kept.who };
  }, []);
  return useMemo(() => ({ give, forget, press }), [give, forget, press]);
}
