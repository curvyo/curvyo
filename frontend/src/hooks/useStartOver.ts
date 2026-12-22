// Start over with an empty cloud space and Delete old cloud space (`specs/yccg-cloud` ux-notes 17.7,
// 17.8, criteria 32c and 32d): the two acts' starts with their typed name (`useActStart`), their
// returns (`useActReturn`), and the continuation that founds the new group (`useFounding`). The
// rules are `lib/startOver.ts` and `lib/freshActs.ts`; every word is Rust's.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi } from "@/hooks/useAccount";
import type { ReplaceThen } from "@/hooks/useAccount";
import { useActReturn } from "@/hooks/useActReturn";
import { useActStart } from "@/hooks/useActStart";
import { useFounding } from "@/hooks/useFounding";
import { deleteBody } from "@/lib/accountDelete";
import type { DevicesApi } from "@/lib/devicesApi";
import type { Act, FoundingAct } from "@/lib/freshActs";
import { type OldSpace, type ShownFacts, continuationState, oldRowShown, returnStep, startOverOffered } from "@/lib/startOver";
import { type Person, lastPerson, stillPerson } from "@/lib/person";
import { actAlertText, notStartedText, startOverTexts } from "@/lib/startOverText";

/** The two acts of this hook. */
type OldSpaceAct = Exclude<Act, "found">;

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
  /** The line under the continuation when the new group could not be started, or was not because
   * another tab runs this browser's device; or `""`. */
  notStarted: string;
  /** The outcome of a Start over return, under Restore my devices, or `""`. */
  returnAlert: string;
  /** The account's old cloud space; the row shows while it is not `null`. */
  old: OldSpace | null;
  oldRow: boolean;
  /** The outcome of a Delete old cloud space return, under its button, or `""`. */
  deleteAlert: string;
  /** A refusal at the start of each act, under its Sign in button, or `""`. */
  refused: Record<OldSpaceAct, string>;
  /** The start of each act is being asked ("Opening Keycloak..."). */
  busy: Record<OldSpaceAct, boolean>;
  /** Presses Sign in and start over / Sign in and delete: the unsaved-changes check, then the start;
   * `refocus` runs when the check is cancelled. */
  begin: (act: OldSpaceAct, name: string, refocus: () => void) => void;
  /** Presses Start with an empty cloud space. */
  continueEmpty: () => void;
  /** Why the continuation is greyed: another tab runs this browser's device, or `""`. */
  tabReason: string;
  /** The hidden announcement ("Opening Keycloak...", "Starting..."). */
  status: string;
}

const ACTS = ["start-over", "delete-old"] as const;

export function useStartOver(
  account: AccountApi,
  devices: DevicesApi | undefined,
  replaceThen: ReplaceThen,
  reveal: () => boolean,
  founding: MutableRefObject<FoundingAct | null>,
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
  const { busy, refused, status: startStatus, begin: beginAct } = useActStart(account, replaceThen);
  const [returnAlert, setReturnAlert] = useState("");
  const [deleteAlert, setDeleteAlert] = useState("");
  /** A `done` came to a tab that is not the browser's device: the line under the continuation,
   * for the person who came back. */
  const [otherTab, setOtherTab] = useState<Person | null>(null);
  const { starting, founded, notStarted, status, release, ask, found } = useFounding({ act: "start-over", account, devices, founding });
  const { check } = account;

  // A return from the provider, dealt with once the account and this browser's group are known.
  useActReturn({
    acts: ACTS,
    account,
    devices,
    reveal,
    deal: (back, seen) => {
      const step = returnStep(back, {
        signedIn: seen.me.signedIn,
        holdsGroup: inGroup,
        deviceTab: devices?.deviceTab ?? "pending",
        linkedGroup: seen.linkedGroup,
        old: seen.old,
      });
      const text = step.alert === null || !seen.me.signedIn ? "" : actAlertText(back.act, step.alert, seen.me.provider);
      if (back.act === "start-over") {
        setReturnAlert(text);
      } else {
        setDeleteAlert(text);
      }
      if (step.step === "ask") {
        ask((answer) => {
          if (answer === "retry") {
            // The continuation carries the line and is the retry.
            return;
          }
          // Not this session's act (a link, a reload, too late), or it cannot be told: no line, since
          // the old space may be set aside; the account is read and the block shows what it holds.
          account.settleWish(answer === "signed-out" ? { ...account.wish, button: "" } : { ...account.wish, heading: true });
          check();
        });
        return;
      }
      // No founding: the hold the `done` return began with ends (another tab did it, or the
      // account is not this browser's any more).
      release();
      setOtherTab(step.step === "other-tab" ? lastPerson(null, seen.me) : null);
      account.settleWish({ ...account.wish, heading: true });
    },
  });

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

  const begin = useCallback(
    (act: OldSpaceAct, name: string, refocus: () => void) => {
      beginAct(act, deleteBody(name), {
        begun: () => {
          setReturnAlert("");
          setDeleteAlert("");
          setOtherTab(null);
        },
        refocus,
        // The account changed under the page: the block reads what it holds now, the focus on the
        // Account heading (the confirm that held it is gone).
        changed: () => {
          account.settleWish({ ...account.wish, heading: true });
          account.check();
        },
      });
    },
    [account, beginAct],
  );
  const continueEmpty = useCallback(() => {
    if (found()) {
      setOtherTab(null);
    }
  }, [found]);
  if (otherTab !== null && !stillPerson(otherTab, view?.me ?? null)) {
    setOtherTab(null);
  }
  const refusedText = (act: OldSpaceAct) => (refused[act] === null ? "" : actAlertText(act, refused[act], provider));

  return {
    name: view?.name ?? "",
    offered: startOverOffered(facts),
    continuation: continuationState(facts, { running: starting, founded }) !== "none",
    starting: starting && !facts.desktop && signedIn,
    held: starting && !facts.desktop && signedIn,
    notStarted: notStarted !== null ? notStartedText(notStarted) : otherTab !== null ? startOverTexts().otherTab : "",
    returnAlert,
    old,
    oldRow: oldRowShown(facts),
    deleteAlert,
    refused: { "start-over": refusedText("start-over"), "delete-old": refusedText("delete-old") },
    busy,
    begin,
    continueEmpty,
    tabReason: devices?.tabReason ?? "",
    status: startStatus || status,
  };
}
