// The start of a fresh act (`specs/yccg-cloud/ux-notes.md` 17.7, 19.2): the unsaved-changes check,
// the question to the cloud, and the way to the provider. What the cloud's answers mean is
// `lib/freshActs.ts`.

import { useCallback, useEffect, useState } from "react";

import type { AccountApi, ReplaceThen } from "@/hooks/useAccount";
import { ME_TIMEOUT_MS } from "@/lib/account";
import { getText, jsonPost } from "@/lib/fetchText";
import { ACT_PATH, type Act, type ActAlert, readActStart } from "@/lib/freshActs";
import { account_opening_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface ActStartApi {
  /** The start of each act is being asked ("Opening Keycloak..."). */
  busy: Record<Act, boolean>;
  /** The refusal at the start of each act, or `null`. */
  refused: Record<Act, ActAlert | null>;
  /** The hidden announcement ("Opening Keycloak..."). */
  status: string;
  /** Forgets the refusal of `act`. */
  clear: (act: Act) => void;
  /** Starts `act` with `body`; `refocus` runs when the unsaved-changes check is cancelled,
   * `changed` when the account holds something else than the page showed (409 `none`, `linked`).
   * A session that ended puts the focus on the first provider button (14.9). */
  begin: (act: Act, body: string, on: { begun?: () => void; refocus: () => void; changed: () => void; signedOut?: () => void }) => void;
}

const NONE: Record<Act, boolean> = { "start-over": false, "delete-old": false, found: false };
const EMPTY: Record<Act, ActAlert | null> = { "start-over": null, "delete-old": null, found: null };

export function useActStart(account: AccountApi, replaceThen: ReplaceThen): ActStartApi {
  const [busy, setBusy] = useState(NONE);
  const [refused, setRefused] = useState(EMPTY);
  const [status, setStatus] = useState("");
  const me = account.view?.me;
  const provider = me?.signedIn === true ? me.provider : "";
  const hasOld = (account.view?.old ?? null) !== null;
  useEffect(() => {
    // Back from the provider restores the page as it was left: the busy look is cleared.
    const leftPage = (event: PageTransitionEvent) => {
      if (event.persisted) {
        setBusy(NONE);
        setStatus("");
      }
    };
    window.addEventListener("pageshow", leftPage);
    return () => window.removeEventListener("pageshow", leftPage);
  }, []);
  const clear = useCallback((act: Act) => setRefused((now) => ({ ...now, [act]: null })), []);
  const begin = useCallback<ActStartApi["begin"]>(
    (act, body, on) => {
      const start = async () => {
        setBusy((now) => ({ ...now, [act]: true }));
        clear(act);
        on.begun?.();
        setStatus(account_opening_text(provider));
        const answer = await getText(ACT_PATH[act], jsonPost(body), ME_TIMEOUT_MS * 2);
        const read = readActStart(provider, hasOld, answer.status, answer.text);
        if (read.kind === "go") {
          window.location.assign(read.location);
          return;
        }
        setBusy((now) => ({ ...now, [act]: false }));
        setStatus("");
        if (read.kind === "alert") {
          setRefused((now) => ({ ...now, [act]: read.alert }));
        } else if (read.kind === "signedOut") {
          // Neither this nor `changed` has a sentence of its own: the block reads who is signed in
          // and what the account holds again. The confirm that held the focus is gone.
          on.signedOut?.();
          account.settleWish({ ...account.wish, button: "" });
          account.check();
        } else {
          on.changed();
        }
      };
      replaceThen("sign-in", start, on.refocus);
    },
    [account, clear, hasOld, provider, replaceThen],
  );
  return { busy, refused, status, clear, begin };
}
