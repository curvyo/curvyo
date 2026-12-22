// Start in this browser (`specs/yccg-cloud` ux-notes 19, criterion 133): the slot of the Account
// block, the confirm and its start (`useActStart`), the return (`useActReturn`), the founding
// (`useFounding`), its retry (`useStartRetry`), and the offer of a recovery code after it. The rules are
// `lib/startHere.ts`; every word is Rust's.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi, ReplaceThen } from "@/hooks/useAccount";
import { useActReturn } from "@/hooks/useActReturn";
import { useActStart } from "@/hooks/useActStart";
import { accountNamesGroup, focusWhenThere, sleep, useFounding } from "@/hooks/useFounding";
import { useStartRetry } from "@/hooks/useStartRetry";
import type { LinkApi } from "@/hooks/useLinkAccount";
import type { DevicesApi } from "@/lib/devicesApi";
import type { FoundingAct } from "@/lib/freshActs";
import { type FoundingEnd, mayFound } from "@/lib/founding";
import { lastPerson } from "@/lib/person";
import { type SlotFacts, hereReturn, openConfirmStep, slotOf, startHereOffered } from "@/lib/startHere";
import { firstText, hereAlertText, hereNotStartedText, startHereTexts } from "@/lib/startHereText";

export interface StartHereApi {
  /** What the slot draws: nothing of this action, its button, the confirm, "Starting...", or the
   * recovery code right after it. */
  show: "none" | "button" | "confirm" | "starting" | "code";
  /** Why New workspace and Add device are greyed: the control of the slot to press first, or `""`. */
  first: string;
  /** Why the button is greyed: another tab runs this browser's device, or `""`. */
  tabReason: string;
  provider: string;
  /** The line under the button: a return's outcome, or why the founding did not start; or `""`. */
  line: string;
  /** The refusal at the start, under the confirm, or `""`. */
  refused: string;
  /** The account has devices already: the line under Restore my devices. */
  already: boolean;
  /** The start is being asked ("Opening Keycloak..."). */
  busy: boolean;
  /** My devices stays hidden: the founding runs. */
  held: boolean;
  /** The hidden announcement. */
  status: string;
  /** The button: opens the confirm, or tries again without one (19.3). */
  press: () => void;
  cancel: () => void;
  /** Start in this browser in the confirm. */
  start: () => void;
  /** The unsaved-changes check was cancelled: the confirm's action wants the focus. A wish, not a
   * call: the check stands in the File tab, so the confirm is mounted anew. */
  toAction: boolean;
  /** The action took the focus. */
  actionFocused: () => void;
}

const ACTS = ["found"] as const;
/** How long the recovery code step waits for the group to be ready for it (ms). */
const CODE_MS = 5_000;
const RESTORE = '[data-restore-open="account"]';

/** Whether a restore or a Join runs in this tab: the slot stays empty, as the Restore entry (17.1). */
function restoring(devices: DevicesApi | undefined): boolean {
  if (devices === undefined) {
    return false;
  }
  const { restore, pairing } = devices;
  const joins = pairing !== null && !pairing.opener && pairing.view.phase !== "failed";
  return restore.running || restore.joinedStatus !== "" || (restore.form?.busy ?? "") !== "" || devices.joining || joins;
}

export function useStartHere(deps: {
  account: AccountApi;
  devices: DevicesApi | undefined;
  link: LinkApi;
  replaceThen: ReplaceThen;
  reveal: () => boolean;
  founding: MutableRefObject<FoundingAct | null>;
}): StartHereApi {
  const { account, devices, replaceThen, reveal, founding } = deps;
  const latest = useRef(deps);
  useEffect(() => {
    latest.current = deps;
  });
  const view = account.view;
  const me = view?.me;
  const signedIn = me?.signedIn === true;
  const provider = me?.signedIn === true ? me.provider : "";
  const facts: SlotFacts = {
    desktop: view?.app === true || devices === undefined,
    signedIn,
    inGroup: devices?.view != null && !devices.view.removed,
    groupKnown: devices?.groupKnown === true,
    linkedGroup: view?.linkedGroup,
    old: view?.old,
    deviceTab: devices?.deviceTab ?? "pending",
    restoring: restoring(devices),
  };
  const [open, setOpen] = useState(false);
  const [line, setLine] = useState("");
  /** A `done` came to a tab that is not the browser's device: the line, with the button as the retry. */
  const [otherTab, setOtherTab] = useState(false);
  const [already, setAlready] = useState(false);
  const [toAction, setToAction] = useState(false);
  const { busy, refused, status: startStatus, clear: clearRefused, begin } = useActStart(account, replaceThen);

  /** The account has devices by now: Restore my devices takes the slot, with the line and the focus. */
  const showAlready = useCallback((restore: boolean) => {
    setAlready(true);
    if (restore) {
      void focusWhenThere(RESTORE);
    } else {
      // The account's answer did not come: the line stands alone.
      const { account: now } = latest.current;
      now.settleWish({ ...now.wish, heading: true });
    }
  }, []);

  const forgetRetry = useRef<() => void>(() => undefined);
  /** The founding ended: the recovery code follows a link that is done, the loser shows the ways to
   * the account's devices, and a link without an answer is the Link row's. */
  const ended = useCallback(
    async (end: FoundingEnd): Promise<string | undefined> => {
      // The group is stored or gone: nothing is left to try again without a confirm.
      forgetRetry.current();
      if (end.kind === "linked" && end.word === "done") {
        for (const began = Date.now(); Date.now() - began < CODE_MS; await sleep(100)) {
          if (latest.current.devices?.recovery.open("account") === true) {
            return "";
          }
        }
        return "[data-recovery-open]";
      }
      if (end.kind === "linked" && end.word === "linked-account") {
        latest.current.account.check();
        showAlready(await accountNamesGroup(() => latest.current.account.view?.linkedGroup));
        return "";
      }
      if (end.kind === "kept") {
        latest.current.link.refused(end.word);
      } else if (end.kind === "no-answer") {
        latest.current.link.unanswered();
      }
      return undefined;
    },
    [showAlready],
  );
  const founder = useFounding({ act: "found", account, devices, founding, ended });
  const { ask: askCloud, again, clear: clearFounder, release } = founder;

  /** The person signed in is not the one the retry was given for: the hidden group goes too. */
  const letGo = useCallback(() => {
    latest.current.devices?.letGoHidden();
    clearFounder();
    setOtherTab(false);
  }, [clearFounder]);
  const { give, forget, press: retryPress } = useStartRetry(me ?? null, letGo);
  useEffect(() => {
    forgetRetry.current = forget;
  }, [forget]);

  const ask = useCallback(() => {
    askCloud(
      (answer, who) => {
        const now = latest.current.account;
        if (answer === "retry") {
          // Only an unanswered question can be asked again; the button is that retry.
          give("ask", who);
          return;
        }
        forget();
        if (answer === "signed-out") {
          now.settleWish({ ...now.wish, button: "" });
          now.check();
          return;
        }
        setLine(hereAlertText({ kind: answer === "failed" ? "failed" : "incomplete" }, "", ""));
        now.settleWish({ ...now.wish, heading: true });
      },
      (who) => give("confirmed", who),
    );
  }, [askCloud, forget, give]);

  useActReturn({
    acts: ACTS,
    account,
    devices,
    reveal,
    deal: (back, seen) => {
      const step = hereReturn(back, { ...facts, signedIn: seen.me.signedIn, linkedGroup: seen.linkedGroup, old: seen.old });
      if (step.do === "ask") {
        ask();
        return;
      }
      release();
      if (step.do === "other-tab") {
        // Nothing is asked here: the press asks the cloud, once this tab is the device.
        give("ask", lastPerson(null, seen.me));
        setOtherTab(true);
      }
      if (step.do === "linked") {
        showAlready(true);
        return;
      }
      if (step.do === "empty") {
        void focusWhenThere("[data-start-empty]");
        return;
      }
      if (step.do === "alert") {
        setLine(hereAlertText(step.alert, provider, seen.name));
      }
      account.settleWish({ ...account.wish, heading: true });
    },
  });

  // An open confirm and the account's latest answer (19.1): a group or an old space closes it.
  const step = openConfirmStep(facts);
  useEffect(() => {
    if (!open || step === "stay") {
      return;
    }
    // State of its own, after the render that found the change.
    queueMicrotask(() => {
      setOpen(false);
      clearRefused("found");
      if (step === "linked") {
        showAlready(true);
      } else if (step === "empty") {
        void focusWhenThere("[data-start-empty]");
      }
    });
  }, [open, step, clearRefused, showAlready]);

  // One form at a time (19.1): an opened Restore form closes the confirm, and takes the line's place.
  const restoreForm = devices?.restore.form != null;
  if (open && restoreForm) {
    setOpen(false);
  }
  if (already && (restoreForm || facts.inGroup || (view !== null && !signedIn))) {
    setAlready(false);
  }
  if (otherTab && (facts.inGroup || typeof facts.linkedGroup === "string")) {
    // The other tab started the devices, or another browser did.
    setOtherTab(false);
  }
  // Signed out under the code step: the block is gone, so the code goes with it (17.3 "Closed early").
  const code = devices?.recovery.form?.where === "account";
  const cancelCode = devices?.recovery.cancel;
  useEffect(() => {
    if (code && me?.signedIn === false) {
      cancelCode?.();
    }
  }, [code, me?.signedIn, cancelCode]);

  const press = useCallback(() => {
    const { devices: now } = latest.current;
    if (now === undefined || !mayFound(now)) {
      return;
    }
    if (now.restore.form !== null) {
      now.restore.cancel();
    }
    setLine("");
    setOtherTab(false);
    setToAction(false);
    clearFounder();
    const next = retryPress();
    if (next.step === "ask") {
      ask();
    } else if (next.step === "found") {
      again(next.who, () => {
        forget();
        letGo();
        latest.current.account.check();
      });
    } else {
      forget();
      setOpen(true);
    }
  }, [again, ask, clearFounder, forget, letGo, retryPress]);

  const cancel = useCallback(() => {
    setOpen(false);
    clearRefused("found");
  }, [clearRefused]);

  const actionFocused = useCallback(() => setToAction(false), []);
  const start = useCallback(() => {
    begin("found", "{}", {
      refocus: () => setToAction(true),
      // The account has a group or an old space by now: its answer closes the confirm (`step`).
      changed: () => latest.current.account.check(),
      signedOut: () => setOpen(false),
    });
  }, [begin]);

  const held = founder.starting && signedIn && !facts.desktop;
  const slot = slotOf(facts, founder.notStarted !== null || otherTab);
  const confirm = open && signedIn && !facts.desktop && !facts.inGroup;
  const show = code ? "code" : held ? "starting" : confirm ? "confirm" : startHereOffered(slot) ? "button" : "none";
  const notStarted = founder.notStarted === null ? "" : hereNotStartedText(founder.notStarted);
  return {
    show,
    first: firstText(slot),
    tabReason: devices?.tabReason ?? "",
    provider,
    line: notStarted || (otherTab ? startHereTexts().otherTab : line),
    refused: refused.found === null ? "" : hereAlertText(refused.found, provider, view?.name ?? ""),
    already,
    busy: busy.found,
    held,
    status: startStatus || founder.status,
    press,
    cancel,
    start,
    toAction,
    actionFocused,
  };
}
