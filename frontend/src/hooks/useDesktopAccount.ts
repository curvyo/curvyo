// The Account block on the desktop (`specs/yccg-cloud/ux-notes.md` 16): the cloud of the Server
// row, who is signed in on it, a sign-in through the system browser, sign out and the session
// that ended. The host makes every request and answers only the cloud's own words (the bearer
// never enters this page); the rules are `lib/accountApp.ts` and `lib/account.ts`; every word is
// Rust's. Nothing is asked before the Share tab is shown, and never on a timer.

import { useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi, AccountView } from "@/hooks/useAccount";
import {
  type Alert,
  type FocusWish,
  type Me,
  NO_WISH,
  type Provider,
  flagAfterMe,
  readFlag,
  readProviderFlag,
  signInAgainStep,
  writeFlag,
  writeProviderFlag,
  STATUS_MS,
} from "@/lib/account";
import { accountTexts } from "@/lib/accountText";
import {
  type CloudMeAnswer,
  type DesktopCloud,
  POLL_MS,
  type Progress,
  alertOfEnding,
  readCloudMe,
  readHostSignOut,
  type HostRaw,
} from "@/lib/accountApp";
import { readLinkedGroup } from "@/lib/relayCredential";
import { onTicketSignedOut, relayCredentials } from "@/lib/relayCredentialState";
import { readAccountUsage, type AccountUsage } from "@/lib/accountDelete";
import { afterReady, endedElsewhere, safeText } from "@/lib/desktopStart";
import { type ReachWord, recheckDue } from "@/lib/sessionRecheck";
import { wasmReady } from "@/lib/editorSession";
import { invoke, isTauri } from "@/platform/host";
import {
  account_shown_name,
  account_signed_in_status,
  account_still_signed_in,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

const NOT_CONNECTED: Progress = { kind: "done", word: "notConnected", provider: "", reference: "", wait: 0 };

/** A host call that failed is no answer (`null`). */
async function ask<T>(call: () => Promise<T>): Promise<T | null> {
  try {
    return await call();
  } catch {
    return null;
  }
}

/** What the page knows that decides a second start check (`lib/sessionRecheck.ts`). */
export interface RecheckSignals {
  /** The Server row's reachability. */
  reach: ReachWord;
  /** A dial of the cloud was refused `login-required`. */
  refused: boolean;
}

/** The Account block of the cloud the Server row holds (`""`: none, nothing is ever asked). */
export function useDesktopAccount(address: string, signals: RecheckSignals): AccountApi {
  const [cloud, setCloud] = useState<DesktopCloud | null>(null);
  const [providers, setProviders] = useState<Provider[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [waiting, setWaiting] = useState<{ address: string | null } | null>(null);
  const [alert, setAlert] = useState<Alert | null>(null);
  const [still, setStill] = useState("");
  const [status, setStatus] = useState("");
  const [signingOut, setSigningOut] = useState(false);
  const [linkedGroup, setLinkedGroup] = useState<string | null | undefined>(undefined);
  const [usage, setUsage] = useState<AccountUsage | null>(null);
  const [wish, setWish] = useState<FocusWish>(NO_WISH);
  // The name as the module words it, read once the module is ready: the render never calls it.
  const [shownName, setShownName] = useState("");
  const flagRef = useRef(readFlag(() => window.localStorage));
  const generation = useRef(0);
  const run = useRef(0);
  const shown = useRef(false);
  const meRef = useRef<Me | null>(null);
  // The person pressed Sign out: the next check finds the session gone and says nothing of it.
  const voluntary = useRef(false);

  const check = useCallback(async (): Promise<Me | null> => {
    generation.current += 1;
    const mine = generation.current;
    if (address === "") {
      return null;
    }
    // The host answers before the wasm module is ready; everything below reads texts from it.
    const answer = await afterReady(wasmReady, ask(() => invoke<CloudMeAnswer>("cloud_me", { address })));
    if (mine !== generation.current) {
      return null;
    }
    const read = answer === null ? null : readCloudMe(answer);
    if (read === null) {
      // No block. A cloud that did not answer is not "signed out" (as in a browser): what the
      // connections know of a session stays, and the next check asks again; a Server row that was
      // never a cloud with login keeps the desktop as it was (no ticket, no wait).
      if (meRef.current === null) {
        relayCredentials.setPlace(false);
      }
      meRef.current = null;
      setCloud(null);
      return null;
    }
    relayCredentials.setPlace(true, address);
    relayCredentials.setSession(read.me.signedIn);
    if (read.me.signedIn) {
      writeProviderFlag(() => window.localStorage, read.me.providerId);
      const raw = await ask(() => invoke<HostRaw>("cloud_account", { address }));
      if (mine !== generation.current) {
        return null;
      }
      setLinkedGroup(raw !== null && raw.status === 200 ? readLinkedGroup(raw.body) : undefined);
      setUsage(raw !== null && raw.status === 200 ? readAccountUsage(raw.body) : null);
    } else {
      setLinkedGroup(undefined);
      setUsage(null);
      setProviders(read.me.providers);
    }
    const before = meRef.current;
    meRef.current = read.me;
    if (endedElsewhere(before, read.me, voluntary.current)) {
      setStatus(safeText(() => accountTexts().sessionEnded));
    }
    const own = read.me.signedIn ? read.me.name : null;
    setShownName(own === null ? "" : safeText(() => account_shown_name(own)));
    const next = flagAfterMe(flagRef.current, read.me);
    if (next !== flagRef.current) {
      flagRef.current = next;
      writeFlag(() => window.localStorage, next);
    }
    setCloud(read);
    return read.me;
  }, [address]);

  // A ticket request that found the session gone: this page reads who is signed in again.
  useEffect(() => onTicketSignedOut(() => void check()), [check]);

  // At start a desktop that held a session asks the host once for its cloud, before any tab is
  // shown: its connections wait for the answer (`RelayCredentials`) so the first dial presents
  // a ticket. No Server row is no cloud, and the wait ends. One that never held a session asks
  // nothing before the Share tab is shown.
  useEffect(() => {
    if (!isTauri) {
      return;
    }
    if (address === "") {
      relayCredentials.setPlace(false);
    } else if (flagRef.current) {
      void check();
    }
  }, [address, check]);

  // A start check that got no answer (cloud down, `/api/me` hanging) runs again when the Server row
  // turns Connected and while a dial is refused with the session still unknown; one at a time, with a
  // back-off while the host gets no answer. Nothing is asked of a device that never held a session.
  const { reach, refused } = signals;
  const recheck = useRef<{ prev: ReachWord; lastAt: number | null; failures: number; inFlight: boolean }>({
    prev: reach,
    lastAt: null,
    failures: 0,
    inFlight: false,
  });
  useEffect(() => {
    const state = recheck.current;
    const step = () => {
      const now = Date.now();
      const due = recheckDue({
        desktop: isTauri && address !== "",
        hadSession: flagRef.current,
        known: meRef.current !== null,
        inFlight: state.inFlight,
        reach,
        prevReach: state.prev,
        refused,
        now,
        lastAt: state.lastAt,
        failures: state.failures,
      });
      state.prev = reach;
      if (!due) {
        return;
      }
      state.inFlight = true;
      state.lastAt = now;
      void check().then((me) => {
        state.inFlight = false;
        state.failures = me === null ? state.failures + 1 : 0;
      });
    };
    step();
    if (!(isTauri && refused)) {
      return undefined;
    }
    const timer = window.setInterval(step, 1000);
    return () => window.clearInterval(timer);
  }, [address, check, reach, refused]);

  // Another Server row: what was known of the old one is gone, and nothing is asked until the Share
  // tab is shown.
  useEffect(
    () => () => {
      generation.current += 1;
      meRef.current = null;
      setCloud(null);
    },
    [address],
  );

  useEffect(() => {
    const focused = () => {
      if (shown.current) {
        void check();
      }
    };
    window.addEventListener("focus", focused);
    return () => window.removeEventListener("focus", focused);
  }, [check]);

  useEffect(() => {
    if (status === "") {
      return undefined;
    }
    const timer = window.setTimeout(() => setStatus(""), STATUS_MS);
    return () => window.clearTimeout(timer);
  }, [status]);

  const finish = useCallback(
    async (provider: string, ending: Extract<Progress, { kind: "done" }>) => {
      setBusy(null);
      setWaiting(null);
      const failed = alertOfEnding(ending);
      setAlert(failed);
      if (failed !== null) {
        // The provider button the line stands under is the retry.
        setWish((w) => (shown.current ? { ...w, button: ending.provider || provider } : w));
        return;
      }
      const me = await check();
      setStill("");
      if (me !== null && me.signedIn) {
        setStatus(safeText(() => account_signed_in_status(account_shown_name(me.name))));
        setWish((w) => (shown.current ? { ...w, heading: true } : w));
      }
    },
    [check],
  );

  const signIn = useCallback(
    (provider: string) => {
      if (busy !== null) {
        return;
      }
      run.current += 1;
      const mine = run.current;
      setBusy(provider);
      setAlert(null);
      setStill("");
      setWaiting({ address: null });
      void (async () => {
        let progress = (await ask(() => invoke<Progress>("cloud_sign_in_start", { address, provider }))) ?? NOT_CONNECTED;
        while (progress.kind === "waiting" && mine === run.current) {
          setWaiting({ address: progress.address });
          await new Promise((resolve) => window.setTimeout(resolve, POLL_MS));
          if (mine !== run.current) {
            return;
          }
          progress = (await ask(() => invoke<Progress>("cloud_sign_in_read"))) ?? NOT_CONNECTED;
        }
        if (mine !== run.current) {
          return;
        }
        if (progress.kind === "done") {
          await finish(provider, progress);
          return;
        }
        setBusy(null);
        setWaiting(null);
      })();
    },
    [address, busy, finish],
  );

  const cancel = useCallback(() => {
    if (busy === null) {
      return;
    }
    const provider = busy;
    run.current += 1;
    void ask(() => invoke<void>("cloud_sign_in_cancel"));
    setBusy(null);
    setWaiting(null);
    setAlert(null);
    setWish((w) => ({ ...w, button: provider }));
  }, [busy]);

  const leave = useCallback(
    async (everywhere: boolean) => {
      const now = meRef.current;
      setSigningOut(true);
      setAlert(null);
      setStatus(safeText(() => accountTexts().signingOut));
      voluntary.current = true;
      const word = (await ask(() => invoke<string>("cloud_sign_out", { address, everywhere }))) ?? "offline";
      setSigningOut(false);
      const failed = readHostSignOut(word);
      if (failed !== null) {
        voluntary.current = false;
        setStatus("");
        setAlert(failed);
        return;
      }
      flagRef.current = false;
      writeFlag(() => window.localStorage, false);
      const text = now?.signedIn ? safeText(() => account_still_signed_in(now.provider)) : "";
      setStatus(text);
      setStill(text);
      setWish((w) => ({ ...w, button: "" }));
      void check().then(() => {
        voluntary.current = false;
      });
    },
    [address, check],
  );

  const signInAgain = useCallback(() => {
    const me = cloud?.me;
    const listed = me !== undefined && !me.signedIn ? me.providers : providers;
    const step = signInAgainStep(readProviderFlag(() => window.localStorage), listed);
    if (step.act === "sign-in") {
      signIn(step.provider);
    } else {
      setWish((w) => ({ ...w, heading: true }));
    }
  }, [cloud, providers, signIn]);

  const checkNow = useCallback(() => void check(), [check]);
  const watch = useCallback((on: boolean) => {
    shown.current = on;
  }, []);
  const me = cloud?.me ?? null;
  const view: AccountView | null =
    cloud !== null && me !== null
      ? {
          me,
          providers: me.signedIn ? providers : me.providers,
          busy,
          alert,
          ended: cloud.ended && !me.signedIn,
          // The recovery code's record write needs a session on a required cloud, as in a browser
          // (b4a UX review 3, N2): Make is greyed by the same rule.
          login: cloud.login,
          still,
          signingOut,
          name: me.signedIn ? shownName : "",
          linkedGroup: me.signedIn ? linkedGroup : undefined,
          usage: me.signedIn ? usage : null,
          deleted: false,
          deleteAlert: null,
          deleting: false,
          app: true,
          waiting,
          cloud: cloud.shown,
        }
      : null;
  return {
    view,
    signIn,
    signOut: () => void leave(false),
    signOutEverywhere: () => void leave(true),
    check: checkNow,
    watch,
    cancel,
    signInAgain,
    deleteAccount: () => undefined,
    status,
    sessionUnknown: address !== "" && cloud === null && flagRef.current,
    wish,
    settleWish: setWish,
  };
}
