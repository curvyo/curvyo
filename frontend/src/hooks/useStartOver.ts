// Start over with an empty cloud space and Delete old cloud space (`specs/yccg-cloud` ux-notes 17.7,
// 17.8, criteria 32c and 32d): the two acts' starts (typed name, unsaved-changes check, fresh
// sign-in), their returns read once from the URL fragment, and the continuation that founds the
// new group (`useFounding`). The rules are `lib/startOver.ts` and `lib/freshActs.ts`; every word is
// Rust's.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi } from "@/hooks/useAccount";
import type { ReplaceThen } from "@/hooks/useAccount";
import { useFounding } from "@/hooks/useFounding";
import { ME_TIMEOUT_MS, withoutFragment } from "@/lib/account";
import { deleteBody } from "@/lib/accountDelete";
import type { DevicesApi } from "@/lib/devicesApi";
import { getText, jsonPost } from "@/lib/fetchText";
import { ACT_PATH, type Act, type ActReturn, readActReturn, readActStart } from "@/lib/freshActs";
import { type OldSpace, type ShownFacts, continuationState, oldRowShown, returnStep, startOverOffered } from "@/lib/startOver";
import { returnRecheckDue, returnRecheckWaitMs } from "@/lib/returnRecheck";
import { actAlertText } from "@/lib/startOverText";
import { account_opening_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface StartOverApi {
  /** The display name the typed confirms must equal. */
  name: string;
  /** Start over shows in the Account block's Restore form (17.7). */
  offered: boolean;
  /** Start with an empty cloud space shows above Restore my devices (state S, or its retry). */
  continuation: boolean;
  /** The continuation runs ("Starting..."): from the press (or the `done` return) until the link
   * is confirmed or the step failed. Nothing else of the new group shows meanwhile. */
  starting: boolean;
  /** The group's own blocks (My devices, the Link row) stay hidden: the founding runs. */
  held: boolean;
  /** The line under the continuation when the new group could not be started, or `""`. */
  notStarted: string;
  /** The outcome of a Start over return, under Restore my devices, or `""`. */
  returnAlert: string;
  /** The account's old cloud space; the row shows while it is not `null`. */
  old: OldSpace | null;
  oldRow: boolean;
  /** The outcome of a Delete old cloud space return, under its button, or `""`. */
  deleteAlert: string;
  /** A refusal at the start of each act, under its Sign in button, or `""`. */
  refused: Record<Act, string>;
  /** The start of each act is being asked ("Opening Keycloak..."). */
  busy: Record<Act, boolean>;
  /** Presses Sign in and start over / Sign in and delete: the unsaved-changes check, then the start;
   * `refocus` runs when the check is cancelled. */
  begin: (act: Act, name: string, refocus: () => void) => void;
  /** Presses Start with an empty cloud space. */
  continueEmpty: () => void;
  /** Why the continuation is greyed: another tab runs this browser's device, or `""`. */
  tabReason: string;
  /** The hidden announcement ("Opening Keycloak...", "Starting..."). */
  status: string;
}

// The fragment is read once per page load; a second mount of the hook (React's strict mode) sees
// the same answer, not an emptied address, until the return was dealt with.
let pendingReturn: ActReturn | null | undefined;
function peekReturn(): ActReturn | null {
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
  return pendingReturn;
}

/** The return was dealt with: a second look finds none. */
function consumeReturn(): void {
  pendingReturn = null;
}

/** Whether the page was opened by the `done` return of Start over: the founding is as good as
 * running, so no render shows the half-made state before the effect that starts it. */
function returnedDone(): boolean {
  const back = peekReturn();
  return back !== null && back.act === "start-over" && back.outcome === "done";
}

const NONE: Record<Act, boolean> = { "start-over": false, "delete-old": false };
const EMPTY: Record<Act, string> = { "start-over": "", "delete-old": "" };

export function useStartOver(
  account: AccountApi,
  devices: DevicesApi | undefined,
  replaceThen: ReplaceThen,
  reveal: () => boolean,
  founding: MutableRefObject<boolean>,
): StartOverApi {
  const view = account.view;
  const signedIn = view?.me.signedIn === true;
  const provider = view !== null && view.me.signedIn ? view.me.provider : "";
  const inGroup = devices?.view != null && !devices.view.removed;
  const facts: ShownFacts = {
    desktop: view?.app === true || devices === undefined,
    signedIn,
    inGroup,
    linkedGroup: view?.linkedGroup,
    old: view?.old,
  };
  const old = view?.old ?? null;
  const [busy, setBusy] = useState<Record<Act, boolean>>(NONE);
  const [refused, setRefused] = useState<Record<Act, string>>(EMPTY);
  const [returnAlert, setReturnAlert] = useState("");
  const [deleteAlert, setDeleteAlert] = useState("");
  const { starting, founded, notStarted, status, setStatus, release, found: continueEmpty } = useFounding(account, devices, founding, returnedDone);
  const revealing = useRef(false);
  // The latest of what the async continuation reads after its awaits.
  const latest = useRef({ devices, account, reveal });
  useEffect(() => {
    latest.current = { devices, account, reveal };
  });

  // A return from the provider, dealt with once the account and this browser's group are known.
  const linkedGroup = view?.linkedGroup;
  const known = devices?.groupKnown === true;
  useEffect(() => {
    const back = peekReturn();
    if (back === null || view === null) {
      return;
    }
    if (view.me.signedIn && (linkedGroup === undefined || !known)) {
      return;
    }
    consumeReturn();
    revealing.current = true;
    const step = returnStep(back, { signedIn: view.me.signedIn, holdsGroup: inGroup, linkedGroup, old: view.old });
    const text = step.alert === null || !view.me.signedIn ? "" : actAlertText(back.act, step.alert, view.me.provider);
    // After the render that found the return: its alert and focus are state of their own.
    queueMicrotask(() => {
      if (back.act === "start-over") {
        setReturnAlert(text);
      } else {
        setDeleteAlert(text);
      }
      if (step.found) {
        continueEmpty();
      } else {
        // No founding: the hold the `done` return began with ends (another tab did it, or the
        // account is not this browser's any more).
        release();
        latest.current.account.settleWish({ ...latest.current.account.wish, heading: true });
      }
    });
    // The Share tab opens, retried until the editor session can press it: nothing else renders
    // the panel again when it only becomes ready (UX review b4b minor 10).
    const retry = window.setInterval(() => {
      if (!revealing.current || latest.current.reveal()) {
        revealing.current = false;
        window.clearInterval(retry);
      }
    }, 200);
    window.setTimeout(() => window.clearInterval(retry), 30_000);
  }, [view, linkedGroup, known, inGroup, continueEmpty, release]);

  // A return that waits for the account's answer: the check is asked again, with a growing wait,
  // until the return was dealt with (UX review b4b third pass, M3). Not only the Share tab asks.
  const answered = useRef(view !== null);
  useEffect(() => {
    answered.current = view !== null;
  });
  const { check } = account;
  useEffect(() => {
    let attempts = 0;
    let timer = 0;
    const tick = () => {
      if (peekReturn() === null) {
        return;
      }
      if (returnRecheckDue(true, answered.current)) {
        check();
      }
      timer = window.setTimeout(tick, returnRecheckWaitMs(attempts));
      attempts += 1;
    };
    if (peekReturn() !== null) {
      timer = window.setTimeout(tick, returnRecheckWaitMs(0));
    }
    return () => window.clearTimeout(timer);
  }, [check]);

  // The group of this browser was deleted by the cloud: the account is read again, so the Old cloud
  // space row of a live browser drops without a reload (minor 3).
  const groupDeleted = devices?.view?.deleted === true;
  const wasDeleted = useRef(groupDeleted);
  useEffect(() => {
    if (groupDeleted && !wasDeleted.current) {
      check();
    }
    wasDeleted.current = groupDeleted;
  }, [groupDeleted, check]);

  // A return needs the Share tab; the call is repeated after each render until it is shown.
  useEffect(() => {
    if (revealing.current && reveal()) {
      revealing.current = false;
    }
  });

  const begin = useCallback(
    (act: Act, name: string, refocus: () => void) => {
      const start = async () => {
        setBusy((now) => ({ ...now, [act]: true }));
        setRefused((now) => ({ ...now, [act]: "" }));
        setReturnAlert("");
        setDeleteAlert("");
        setStatus(account_opening_text(provider));
        const answer = await getText(ACT_PATH[act], jsonPost(deleteBody(name)), ME_TIMEOUT_MS * 2);
        const read = readActStart(provider, old !== null, answer.status, answer.text);
        if (read.kind === "go") {
          window.location.assign(read.location);
          return;
        }
        setBusy((now) => ({ ...now, [act]: false }));
        setStatus("");
        if (read.kind === "alert") {
          setRefused((now) => ({ ...now, [act]: actAlertText(act, read.alert, provider) }));
        } else {
          // Signed out (401) or nothing to do (409 none): the block reads who is signed in and what
          // the account holds again; neither has a sentence of its own. The confirm that held the
          // focus is gone: a signed-out block puts it on the first provider button (14.9, as after
          // Sign out), the account that changed under the page on the Account heading.
          account.settleWish(
            read.kind === "signedOut" ? { ...account.wish, button: "" } : { ...account.wish, heading: true },
          );
          account.check();
        }
      };
      replaceThen("sign-in", start, refocus);
    },
    [account, old, provider, replaceThen, setStatus],
  );

  return {
    name: view?.name ?? "",
    offered: startOverOffered(facts),
    continuation: continuationState(facts, { running: starting, founded }) !== "none",
    starting: starting && !facts.desktop && signedIn,
    held: starting && !facts.desktop && signedIn,
    notStarted,
    returnAlert,
    old,
    oldRow: oldRowShown(facts),
    deleteAlert,
    refused,
    busy,
    begin,
    continueEmpty,
    tabReason: devices?.tabReason ?? "",
    status,
  };
}
