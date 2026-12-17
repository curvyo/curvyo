// The Account block's state in the Share tab (`specs/yccg-cloud/ux-notes.md` 14): whether the
// cloud offers login, who is signed in, the JSON start, the outcome of a return read once from the
// URL fragment, sign out and sign out everywhere. The rules are `lib/account.ts`; every word is
// Rust's. Only a browser page on the cloud's own origin asks anything (the desktop app and the
// Pages demo have no cloud place and never reach a request here).

import { useCallback, useEffect, useRef, useState } from "react";

import type { CloudPlace } from "@/lib/cloudOrigin";
import { WELL_KNOWN_PATH } from "@/lib/cloudOrigin";
import {
  type Alert,
  type FocusWish,
  type Login,
  ME_PATH,
  ME_TIMEOUT_MS,
  type Me,
  NO_WISH,
  type Provider,
  type Return,
  SIGN_OUT_EVERYWHERE_PATH,
  SIGN_OUT_PATH,
  START_PATH,
  STATUS_MS,
  blockShown,
  endedShown,
  flagAfterMe,
  readFlag,
  readProviderFlag,
  signInAgainStep,
  writeProviderFlag,
  readLogin,
  readMe,
  readReturn,
  readSignOut,
  readStart,
  returnCheck,
  startBody,
  statusAfterMe,
  withoutFragment,
  writeFlag,
} from "@/lib/account";
import {
  type AccountUsage,
  type DeleteAlert,
  type DeleteReturn,
  deleteBody,
  deleteReturnStep,
  readAccountUsage,
  readDeleteReturn,
  readDeleteStart,
} from "@/lib/accountDelete";
import { ACCOUNT_PATH, readLinkedGroup } from "@/lib/relayCredential";
import { type OldSpace, readOldSpace } from "@/lib/startOver";
import { onTicketSignedOut, relayCredentials } from "@/lib/relayCredentialState";
import type { ReplacingKind } from "@/lib/projectText";
import { accountTexts } from "@/lib/accountText";
import { getText, jsonPost } from "@/lib/fetchText";
import { returnRecheckDue, returnRecheckWaitMs } from "@/lib/returnRecheck";
import {
  account_opening_text,
  account_shown_name,
  account_signed_in_status,
  account_still_signed_in,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The deletion's start (`POST /api/account/delete`, ux-notes 15.6). */
const DELETE_PATH = "/api/account/delete";

/** What the block draws. */
export interface AccountView {
  me: Me;
  /** The providers to sign in with (signed out); the order of the cloud's config. */
  providers: Provider[];
  /** The provider whose sign-in is being started. */
  busy: string | null;
  alert: Alert | null;
  /** "Your sign-in has ended." */
  ended: boolean;
  /** "You are still signed in at Keycloak." ("" when none). */
  still: string;
  /** A sign-out runs. */
  signingOut: boolean;
  /** The cloud's login mode (the desktop's too: Make a recovery code needs a session on a required cloud). */
  login?: Login;
  /** The shown display name (no control or bidirectional characters). */
  name: string;
  /** The account's linked device group room (hex) from `GET /api/account`: `null` none,
   * `undefined` while unknown (signed out, or the cloud did not answer). */
  linkedGroup: string | null | undefined;
  /** The rooms and bytes of `GET /api/account` for the Delete my account sentence; `null` while
   * the cloud has not answered it. */
  usage: AccountUsage | null;
  /** The account's old cloud space from `GET /api/account` (`specs/yccg-cloud` b4b): `null` none,
   * `undefined` while unknown (signed out, the desktop, or the cloud did not answer). */
  old?: OldSpace | null;
  /** "Your account was deleted..." shows above the provider buttons (until the tab is hidden). */
  deleted: boolean;
  /** The outcome under Delete my account that is not a deletion. */
  deleteAlert: DeleteAlert | null;
  /** The deletion's sign-in is being started ("Opening Keycloak..."). */
  deleting: boolean;
  /** The desktop (`specs/yccg-cloud` b3): no admin link, no deletion; the browser has neither
   * field. */
  app?: boolean;
  /** The desktop's sign-in waits for the browser; `address` is the start address to copy when no
   * browser could be opened. */
  waiting?: { address: string | null } | null;
  /** The cloud's address as shown ("cloud.lan"), for the key-store line. */
  cloud?: string;
}

export interface AccountApi {
  /** `null` while the block does not show: no cloud, login off, or nothing answered. */
  view: AccountView | null;
  /** Presses a provider's button; the focus returns to it when the unsaved-changes check is cancelled. */
  signIn: (provider: string) => void;
  signOut: () => void;
  signOutEverywhere: () => void;
  /** Reads the well-known document and `/api/me` again (the Share tab shown, the window focused). */
  check: () => void;
  /** The Share tab is shown (the desktop asks nothing while it is not); the browser ignores it. */
  watch?: (shown: boolean) => void;
  /** Cancel while the desktop waits for the browser. */
  cancel?: () => void;
  /** Sign in again after a session ended while syncing (ux-notes 15.5): the sign-in of the
   * provider the ended session used, else the focus goes to the Account heading. */
  signInAgain: () => void;
  /** Delete my account (ux-notes 15.6): after the unsaved-changes check, starts the fresh sign-in
   * with the deletion intent; `name` is the display name the person typed. `refocus` runs when the
   * check is cancelled. */
  deleteAccount: (name: string, refocus: () => void) => void;
  /** The hidden announcement ("Opening Keycloak...", "Signed in as Marc.", ...): one live region
   * outside the Share tab says it, so it is said once; it empties itself after `STATUS_MS`. */
  status: string;
  /** The desktop signed in once and its cloud has not answered `/api/me` yet: the group's sign-in
   * alert is not drawn meanwhile (a refusal for want of a ticket says nothing of the person). */
  sessionUnknown?: boolean;
  /** What the page still wants to focus (the heading after a return, a provider button after a
   * sign-out or a cancelled check); the block settles each wish when it can meet it. */
  wish: FocusWish;
  settleWish: (wish: FocusWish) => void;
}

/** The unsaved-changes check of the project (`useProject().replaceThen`). */
export type ReplaceThen = (ends: ReplacingKind, then: () => Promise<void> | void, refocus?: () => void) => void;

/** What the fragment held: a sign-in's return, or a deletion's. */
interface Taken {
  signIn: Return | null;
  del: DeleteReturn | null;
}

// The fragment is read once per page load; a second mount of the hook (React's strict mode) sees
// the same answer, not an emptied address.
let taken: Taken | undefined;
function takeReturn(): Taken {
  if (taken === undefined) {
    const hash = typeof window === "undefined" ? "" : window.location.hash;
    taken = { signIn: readReturn(hash), del: readDeleteReturn(hash) };
    if (taken.signIn !== null || taken.del !== null) {
      try {
        window.history.replaceState(null, "", withoutFragment(window.location));
      } catch {
        // an address that cannot be rewritten stays; the next load reads it again, harmlessly
      }
    }
  }
  return taken;
}

/** Whether a sign-in's or a deletion's return still waits for the account's answer: its fragment
 * is not yet read, or read and not yet dealt with by `check`. */
function returnPending(dealt: Taken | undefined): boolean {
  const now = dealt ?? taken;
  if (now !== undefined) {
    return now.signIn !== null || now.del !== null;
  }
  const hash = typeof window === "undefined" ? "" : window.location.hash;
  return readReturn(hash) !== null || readDeleteReturn(hash) !== null;
}

/**
 * The Account block of `place`: nothing unless the page is on a cloud's own origin whose
 * well-known document says login is possible. `reveal` shows the Share tab (and returns whether it
 * is shown) once a return needs it.
 */
export function useAccount(place: CloudPlace, replaceThen: ReplaceThen, reveal: () => boolean): AccountApi {
  const onCloud = place.kind === "cloud";
  const [login, setLogin] = useState<Login | null>(null);
  const [me, setMe] = useState<Me | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [alert, setAlert] = useState<Alert | null>(null);
  const [flag, setFlag] = useState(() => (typeof window === "undefined" ? false : readFlag(() => window.localStorage)));
  const [still, setStill] = useState("");
  const [status, setStatus] = useState("");
  const [signingOut, setSigningOut] = useState(false);
  const [linkedGroup, setLinkedGroup] = useState<string | null | undefined>(undefined);
  const [wish, setWish] = useState<FocusWish>(NO_WISH);
  const [usage, setUsage] = useState<AccountUsage | null>(null);
  const [old, setOld] = useState<OldSpace | null | undefined>(undefined);
  const [deleted, setDeleted] = useState(false);
  const [deleteAlert, setDeleteAlert] = useState<DeleteAlert | null>(null);
  const [deleting, setDeleting] = useState(false);
  const meRef = useRef<Me | null>(null);
  const revealing = useRef(false);
  const back = useRef<Taken | undefined>(undefined);
  const generation = useRef(0);
  const flagRef = useRef(flag);
  // The providers come only with a signed-out answer; a signed-in page keeps the last it saw.
  const [providers, setProviders] = useState<Provider[]>([]);

  // The Share tab opens, retried until the editor session can press it: nothing else renders the
  // panel again when it only becomes ready (UX review b4b minor 10, third pass).
  const revealRef = useRef(reveal);
  useEffect(() => {
    revealRef.current = reveal;
  });
  const askReveal = useCallback(() => {
    revealing.current = true;
    const retry = window.setInterval(() => {
      if (!revealing.current || revealRef.current()) {
        revealing.current = false;
        window.clearInterval(retry);
      }
    }, 200);
    window.setTimeout(() => window.clearInterval(retry), 30_000);
  }, []);

  const check = useCallback(() => {
    if (!onCloud) {
      return;
    }
    generation.current += 1;
    const mine = generation.current;
    void (async () => {
      const known = await getText(WELL_KNOWN_PATH, { credentials: "omit", redirect: "error" }, ME_TIMEOUT_MS);
      if (mine !== generation.current) {
        return;
      }
      const offered = known.status === 200 ? readLogin(known.text) : null;
      if (offered === null) {
        // Not answering: the session stays unknown (a timeout is not "signed out", M3), nothing
        // is changed and the next check asks again; `READY_MS` bounds what connections wait.
        return;
      }
      setLogin(offered);
      if (offered === "off") {
        meRef.current = null;
        setMe(null);
        relayCredentials.setSession(false);
        return;
      }
      const answer = await getText(ME_PATH, { credentials: "same-origin" }, ME_TIMEOUT_MS);
      if (mine !== generation.current) {
        return;
      }
      const read = answer.status === 200 ? readMe(answer.text) : null;
      if (read === null) {
        // No readable answer (timeout, 5xx): unknown, never "signed out"; only a 200 with
        // `signed_in: false` is.
        meRef.current = null;
        setMe(null);
        return;
      }
      relayCredentials.setSession(read.signedIn);
      if (read.signedIn) {
        writeProviderFlag(() => window.localStorage, read.providerId);
        const linked = await getText(ACCOUNT_PATH, { credentials: "same-origin" }, ME_TIMEOUT_MS);
        if (mine !== generation.current) {
          return;
        }
        setLinkedGroup(linked.status === 200 ? readLinkedGroup(linked.text) : undefined);
        setUsage(linked.status === 200 ? readAccountUsage(linked.text) : null);
        setOld(linked.status === 200 ? readOldSpace(linked.text) : undefined);
      } else {
        setLinkedGroup(undefined);
        setUsage(null);
        setOld(undefined);
      }
      const before = meRef.current;
      meRef.current = read;
      // A session that ended elsewhere is announced once; no older announcement outlives a change.
      const ended = before?.signedIn === true && !read.signedIn;
      setStatus((old) => (ended ? accountTexts().sessionEnded : statusAfterMe(old, before, read)));
      if (back.current === undefined) {
        back.current = takeReturn();
      }
      const returnedBoth = back.current;
      const returned = returnedBoth.signIn;
      const deletion = returnedBoth.del;
      back.current = { signIn: null, del: null };
      const next = flagAfterMe(flagRef.current, read);
      if (next !== flagRef.current) {
        flagRef.current = next;
        writeFlag(() => window.localStorage, next);
        setFlag(next);
      }
      if (!read.signedIn) {
        setProviders(read.providers);
      }
      setMe(read);
      if (deletion !== null) {
        // A deletion's return: the outcome is a state line or an alert; a deleted account leaves
        // no "sign-in ended" line behind (ux-notes 15.6).
        const step = deleteReturnStep(deletion, read.signedIn);
        setDeleted(step.deleted);
        setDeleteAlert(step.alert);
        setDeleting(false);
        setAlert(null);
        setStill("");
        if (step.deleted) {
          flagRef.current = false;
          writeFlag(() => window.localStorage, false);
          setFlag(false);
        }
        setStatus(step.deleted ? accountTexts().accountDeleted : "");
        askReveal();
        setWish((w) => ({ ...w, heading: true }));
      }
      if (returned !== null) {
        // A return: the Share tab opens and the heading takes the focus (ux-notes 14.2).
        const outcome = returnCheck(returned, read);
        setAlert(outcome);
        setStill("");
        setStatus(read.signedIn ? account_signed_in_status(account_shown_name(read.name)) : "");
        askReveal();
        setWish((w) => ({ ...w, heading: true }));
      }
    })();
  }, [onCloud, askReveal]);

  // A ticket request that found the session gone: this page reads who is signed in again.
  useEffect(() => onTicketSignedOut(check), [check]);

  useEffect(() => {
    check();
    if (!onCloud) {
      return undefined;
    }
    const hide = () => {
      if (document.hidden) {
        setStill("");
        setDeleted(false);
      }
    };
    const leftPage = (event: PageTransitionEvent) => {
      // Back from the provider restores the page: the busy look is cleared, nothing is shown.
      if (event.persisted) {
        setBusy(null);
        setDeleting(false);
        setStatus("");
      }
    };
    window.addEventListener("focus", check);
    window.addEventListener("pageshow", leftPage);
    document.addEventListener("visibilitychange", hide);
    return () => {
      window.removeEventListener("focus", check);
      window.removeEventListener("pageshow", leftPage);
      document.removeEventListener("visibilitychange", hide);
    };
  }, [check, onCloud]);

  // A return that waits for the answer (no answer under load, a module still compiling): the check
  // is asked again with a growing wait until the return was dealt with (UX review b4b third pass,
  // M3); the Share tab and the window focus are not the only askers.
  useEffect(() => {
    if (!onCloud) {
      return undefined;
    }
    let attempts = 0;
    let timer = 0;
    const tick = () => {
      const pending = returnPending(back.current);
      if (!pending) {
        return;
      }
      if (returnRecheckDue(pending, meRef.current !== null)) {
        check();
      }
      timer = window.setTimeout(tick, returnRecheckWaitMs(attempts));
      attempts += 1;
    };
    timer = window.setTimeout(tick, returnRecheckWaitMs(0));
    return () => window.clearTimeout(timer);
  }, [check, onCloud]);

  // A return needs the Share tab; the call is repeated after each render until it is shown.
  useEffect(() => {
    if (revealing.current && reveal()) {
      revealing.current = false;
    }
  });

  // An announcement that was made is emptied again, so it never lingers beside what is true later.
  useEffect(() => {
    if (status === "") {
      return undefined;
    }
    const timer = window.setTimeout(() => setStatus(""), STATUS_MS);
    return () => window.clearTimeout(timer);
  }, [status]);

  const start = useCallback(
    async (provider: string) => {
      const name = providers.find((p) => p.id === provider)?.name ?? provider;
      setBusy(provider);
      setAlert(null);
      setStill("");
      setStatus(account_opening_text(name));
      const answer = await getText(START_PATH, jsonPost(startBody(provider)), ME_TIMEOUT_MS * 2);
      const read = readStart(provider, answer.status, answer.text);
      if (read.kind === "go") {
        window.location.assign(read.location);
        return;
      }
      setBusy(null);
      setStatus("");
      setAlert(read.alert);
    },
    [providers],
  );

  const signIn = useCallback(
    (provider: string) => {
      // Cancel in the unsaved-changes check brings the focus back to the button that was pressed;
      // the Share tab may not be mounted yet, so the block meets the wish when it is.
      replaceThen("sign-in", () => start(provider), () => setWish((w) => ({ ...w, button: provider })));
    },
    [replaceThen, start],
  );

  const leave = useCallback(
    async (path: string) => {
      const current = me;
      setSigningOut(true);
      setAlert(null);
      setStatus(accountTexts().signingOut);
      const answer = await getText(path, jsonPost("{}"), ME_TIMEOUT_MS * 2);
      const failed = readSignOut(answer.status, answer.text);
      setSigningOut(false);
      if (failed !== null) {
        setStatus("");
        setAlert(failed);
        return;
      }
      flagRef.current = false;
      writeFlag(() => window.localStorage, false);
      setFlag(false);
      const stillText = current?.signedIn ? account_still_signed_in(current.provider) : "";
      setStatus(stillText);
      setStill(stillText);
      // The signed-out view needs the provider list, which the signed-in answer does not carry.
      const signedOut: Me = { signedIn: false, providers };
      meRef.current = signedOut;
      setMe(signedOut);
      // The first provider button takes the focus once the providers are on the page.
      setWish((w) => ({ ...w, button: "" }));
      check();
    },
    [check, me, providers],
  );

  const signInAgain = useCallback(() => {
    const listed = me !== null && !me.signedIn ? me.providers : providers;
    const step = signInAgainStep(readProviderFlag(() => window.localStorage), listed);
    if (step.act === "sign-in") {
      signIn(step.provider);
    } else {
      setWish((w) => ({ ...w, heading: true }));
    }
  }, [me, providers, signIn]);

  const deleteAccount = useCallback(
    (name: string, refocus: () => void) => {
      const provider = me !== null && me.signedIn ? me.provider : "";
      const begin = async () => {
        setDeleting(true);
        setDeleteAlert(null);
        setStatus(account_opening_text(provider));
        const answer = await getText(DELETE_PATH, jsonPost(deleteBody(name)), ME_TIMEOUT_MS * 2);
        const read = readDeleteStart(provider, answer.status, answer.text);
        if (read.kind === "go") {
          window.location.assign(read.location);
          return;
        }
        setDeleting(false);
        setStatus("");
        if (read.kind === "signedOut") {
          // The session ended meanwhile: the block reads who is signed in again.
          check();
          return;
        }
        setDeleteAlert(read.alert);
      };
      replaceThen("sign-in", begin, refocus);
    },
    [check, me, replaceThen],
  );

  const view: AccountView | null =
    onCloud && blockShown(login, me) && me !== null
      ? {
          me,
          providers: me.signedIn ? providers : me.providers,
          busy,
          alert,
          ended: endedShown(flag, me),
          login: login ?? undefined,
          still,
          signingOut,
          name: me.signedIn ? account_shown_name(me.name) : "",
          linkedGroup: me.signedIn ? linkedGroup : undefined,
          usage: me.signedIn ? usage : null,
          old: me.signedIn ? old : undefined,
          deleted,
          deleteAlert,
          deleting,
        }
      : null;
  return {
    view,
    signIn,
    signOut: () => void leave(SIGN_OUT_PATH),
    signOutEverywhere: () => void leave(SIGN_OUT_EVERYWHERE_PATH),
    check,
    signInAgain,
    deleteAccount,
    status,
    wish,
    settleWish: setWish,
  };
}
