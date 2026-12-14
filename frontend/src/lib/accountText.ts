// The words of the Account block, read from Rust (`curvyo-ui-core::account_text`): the fixed
// texts and the text of an alert. No sentence is written here.

import type { Alert, Provider } from "@/lib/account";
import type { LinkAlert } from "@/lib/linkAccount";
import {
  account_cannot_reach_provider,
  account_refused_text,
  account_texts_json,
  account_throttled_text,
  devices_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface AccountTexts {
  account: string;
  signOut: string;
  signOutEverywhere: string;
  signOutEverywhereArmed: string;
  signingOut: string;
  sessionEnded: string;
  signInIncomplete: string;
  signOutFailed: string;
  linkToMyAccount: string;
  link: string;
  cancel: string;
  linking: string;
  linkOnlyAdmin: string;
  linkedWord: string;
  linkedTooltip: string;
  linkRefusedOtherAccount: string;
  linkRefusedOtherGroup: string;
  linkStoreFailed: string;
  linkTimeout: string;
  sessionEndedSync: string;
  signInAgain: string;
}

export function accountTexts(): AccountTexts {
  return JSON.parse(account_texts_json()) as AccountTexts;
}

/** The sentence under the Link row for the answer or failure that ended it. */
export function linkAlertText(alert: LinkAlert): string {
  const t = accountTexts();
  switch (alert) {
    case "linked-room":
      return t.linkRefusedOtherAccount;
    case "linked-account":
      return t.linkRefusedOtherGroup;
    case "store":
      return t.linkStoreFailed;
    case "timeout":
      return t.linkTimeout;
    default:
      return devices_text("not-connected");
  }
}

/** The sentence of an alert; `providers` name the provider the alert is about. */
export function alertText(alert: Alert, providers: readonly Provider[]): string {
  const t = accountTexts();
  switch (alert.kind) {
    case "refused":
      return account_refused_text(alert.ref);
    case "unreachable": {
      const name = providers.find((p) => p.id === alert.provider)?.name;
      // A provider the page does not know cannot be named: the outcome is "did not complete".
      return name === undefined ? t.signInIncomplete : account_cannot_reach_provider(name);
    }
    case "throttled":
      return account_throttled_text(alert.wait);
    case "notConnected":
      return devices_text("not-connected");
    case "signOutFailed":
      return alert.offline ? devices_text("not-connected") : t.signOutFailed;
    default:
      return t.signInIncomplete;
  }
}
