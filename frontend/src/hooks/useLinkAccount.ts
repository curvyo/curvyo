// "Link to my account" of the Account block (`specs/yccg-cloud/ux-notes.md` 15.2, criterion 30):
// the press, the confirm, the group's `Link` and the relay's answer, and the cascade to every
// room this device administers once the group is linked. The rules are `lib/linkAccount.ts`; the
// answer is the device group's (`useDevices`); every word is Rust's.

import { type MutableRefObject, useCallback, useEffect, useRef, useState } from "react";

import type { AccountApi } from "@/hooks/useAccount";
import type { DevicesApi } from "@/lib/devicesApi";
import { backgroundWorkspaces } from "@/lib/backgroundWorkspace";
import {
  IDLE_LINK,
  type LinkFacts,
  type LinkState,
  afterAsk,
  cancelLink,
  inOldGroup,
  isLinked,
  linkShown,
  onLinkOutcome,
  onLinkTick,
  openLink,
} from "@/lib/linkAccount";
import { type FoundingAct } from "@/lib/freshActs";
import { foundingEnd } from "@/lib/founding";
import { linkDue, linkRunKey } from "@/lib/recoveryCode";
import { accountGroupRoom } from "@/lib/restoreSteps";
import { relayCredentials } from "@/lib/relayCredentialState";
import type { WasmSession } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How often a running link looks at the clock (ms). */
const TICK_MS = 1000;

export interface LinkApi {
  /** The Link row shows (a signed-in browser whose group is not the account's). */
  shown: boolean;
  /** This browser's group is the account's: the word "Linked" shows. */
  linked: boolean;
  /** This browser's group is one of the account's old device groups: it reads as linked, no Link
   * row (it still acts for the account), and nothing is cascaded for it. */
  oldGroup: boolean;
  /** The account has no current device group (`linked_group` is `null`): a refusal "other
   * devices" cannot be true. */
  accountHasNoGroup: boolean;
  /** The device is an admin of its group: a member sees the button greyed. */
  admin: boolean;
  state: LinkState;
  /** The button: opens the confirm. */
  open: () => void;
  cancel: () => void;
  /** Link in the confirm. */
  confirm: () => void;
  /** The `Link` of a founding got no answer: the row says so, with Try again (ux-notes 19.5). */
  unanswered: () => void;
  /** The `Link` of a founding was refused with `word` and its group could not be dropped: the row
   * says why, as for a lost Start over. */
  refused: (word: string) => void;
}

/** Every open or background room session links its room too (the cascade of ux-notes 15.2): sent
 * now, or at its next ticketed connection where this device is an admin. Every outcome is silent. */
function linkRooms(open: WasmSession | null): void {
  open?.link_room_to_account();
  for (const runner of backgroundWorkspaces().values()) {
    runner.session.link_room_to_account();
  }
}

export function useLinkAccount(account: AccountApi, devices: DevicesApi, getSession: () => WasmSession | null,
  founding: MutableRefObject<FoundingAct | null>,
): LinkApi {
  const [state, setState] = useState<LinkState>(IDLE_LINK);
  const view = account.view;
  const facts: LinkFacts = {
    signedIn: view?.me.signedIn === true,
    // A removed or deleted group is none: its alert stands, and a Link to it could only fail.
    groupRoom: accountGroupRoom(devices.view, devices.joining),
    linkedGroup: view?.linkedGroup,
    oldGroups: view?.old?.groups,
  };
  const linked = isLinked(facts);
  const oldGroup = inOldGroup(facts);
  const shown = linkShown(facts);
  const seen = useRef(0);
  const { check } = account;
  /** The key the backup records were last linked under (`linkRunKey`). */
  const lastLinked = useRef("");

  // The relay's answer to the group's `Link`.
  const outcome = devices.linkOutcome;
  useEffect(() => {
    if (outcome === null || outcome.id === seen.current) {
      return;
    }
    seen.current = outcome.id;
    const act = founding.current;
    if (act !== null && foundingEnd(act, outcome.word) === "drop") {
      // Start in this browser lost the race: the group goes, so the row has nothing to say (a group
      // that cannot be dropped comes back as `refused`).
      return;
    }
    setState((now) => onLinkOutcome(now, outcome.word, act !== null));
    if (act !== null && (outcome.word === "linked-account" || outcome.word === "linked-room")) {
      // The founding lost: the account is read again so the row's facts are the cloud's now.
      check();
    }
    if (outcome.word === "done") {
      // The account's linked group changed: the word "Linked" and the cascade follow, and the
      // backup records are linked again (ux-notes 17.6, "at Link to my account").
      lastLinked.current = "";
      check();
    }
  }, [outcome, check, founding]);

  // A group that is the account's links the rooms it administers on every connection, and the
  // rooms already open link now.
  useEffect(() => {
    relayCredentials.wantRoomLinks(linked);
    if (linked) {
      linkRooms(getSession());
    }
  }, [linked, getSession]);

  // The backup records the device holds join the account (UX review b4a Major 1): at Link to my
  // account, once per signed-in session of a linked group, after a code was made or replaced.
  const runKey = linkRunKey({
    signedIn: facts.signedIn,
    linked,
    online: devices.view?.online === true,
    room: facts.groupRoom,
    codes: devices.recovery.rows.map((row) => row.member),
  });
  const { linkBackups } = devices;
  useEffect(() => {
    if (linkDue(runKey, lastLinked.current)) {
      // A new key after Link to my account forgets what this session linked before.
      const again = lastLinked.current === "";
      lastLinked.current = runKey;
      linkBackups(again);
    }
  }, [runKey, linkBackups]);

  // An answer that does not come in 30 s.
  const running = state.phase === "linking";
  useEffect(() => {
    if (!running) {
      return undefined;
    }
    const timer = window.setInterval(() => setState((now) => onLinkTick(now, Date.now())), TICK_MS);
    return () => window.clearInterval(timer);
  }, [running]);

  // A session that ended elsewhere shows the signed-out block, not a Link on an old ticket.
  const open = useCallback(() => {
    setState((now) => openLink(now));
    check();
  }, [check]);

  // The row went away (signed out, a group that is now the account's): no stale confirm later.
  if (!shown && state.phase === "confirm") {
    setState(IDLE_LINK);
  }
  const cancel = useCallback(() => setState((now) => cancelLink(now)), []);
  const linkGroup = devices.linkGroup;
  const online = devices.view?.online === true;
  const confirm = useCallback(() => {
    check();
    const answer = online ? linkGroup() : "";
    setState(afterAsk(answer, online, Date.now()));
  }, [check, linkGroup, online]);

  const unanswered = useCallback(() => setState({ ...IDLE_LINK, alert: "timeout" }), []);

  const refused = useCallback(
    (word: string) => {
      setState((now) => onLinkOutcome(now, word, true));
      check();
    },
    [check],
  );

  return { shown, linked, oldGroup, accountHasNoGroup: view?.linkedGroup === null, admin: devices.view?.admin === true, state, open, cancel, confirm, unanswered, refused };
}
