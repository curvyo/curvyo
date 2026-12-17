// The words of the Account block, read from Rust (`curvyo-ui-core::account_text`): the fixed
// texts and the text of an alert. No sentence is written here.

import type { Alert, Provider } from "@/lib/account";
import type { DeleteAlert } from "@/lib/accountDelete";
import type { LinkAlert } from "@/lib/linkAccount";
import {
  account_cannot_reach_provider,
  account_delete_not_fresh,
  account_delete_throttled,
  account_delete_unreachable,
  account_refused_text,
  account_app_texts_json,
  account_no_key_store_text,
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
  linkRefusedOldSpace: string;
  linkRefusedFoundingLost: string;
  /** Leave my devices' accessible description after a lost founding (b4b pass 4, minor 1). */
  leaveAfterFoundingLost: string;
  linkStoreFailed: string;
  linkTimeout: string;
  sessionEndedSync: string;
  signInAgain: string;
  openCloudAdmin: string;
  openCloudAdminName: string;
  deleteMyAccount: string;
  signInAndDelete: string;
  accountDeleted: string;
  deleteOtherAccount: string;
  deleteIncomplete: string;
  deleteFailed: string;
}

export function accountTexts(): AccountTexts {
  return JSON.parse(account_texts_json()) as AccountTexts;
}

/** The fixed words of the desktop sign-in and the sessions list. */
export interface AccountAppTexts {
  browserNotOpened: string;
  signInAddress: string;
  sessions: string;
  sessionBrowser: string;
  sessionApp: string;
  showAll: string;
  revokeTooltip: string;
}

export function accountAppTexts(): AccountAppTexts {
  return JSON.parse(account_app_texts_json()) as AccountAppTexts;
}

/** The sentence under the Link row for the answer or failure that ended it. */
export function linkAlertText(alert: LinkAlert, accountHasNoGroup = false): string {
  const t = accountTexts();
  switch (alert) {
    case "linked-room":
      return t.linkRefusedOtherAccount;
    case "linked-account":
      // No current group on the account: "other devices" would be false, the group is its old space.
      return accountHasNoGroup ? t.linkRefusedOldSpace : t.linkRefusedOtherGroup;
    case "founding-lost":
      return t.linkRefusedFoundingLost;
    case "store":
      return t.linkStoreFailed;
    case "timeout":
      return t.linkTimeout;
    default:
      return devices_text("not-connected");
  }
}

/** The sentence of an alert; `providers` name the provider the alert is about. */
export function alertText(alert: Alert, providers: readonly Provider[], cloud = ""): string {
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
    case "noKeyStore":
      return account_no_key_store_text(cloud);
    case "signOutFailed":
      return alert.offline ? devices_text("not-connected") : t.signOutFailed;
    default:
      return t.signInIncomplete;
  }
}

/** The sentence under Delete my account for the outcome of the deletion's sign-in; `provider` is
 * the name of the provider of the signed-in session. */
export function deleteAlertText(alert: DeleteAlert, provider: string): string {
  const t = accountTexts();
  switch (alert.kind) {
    case "otherAccount":
      return t.deleteOtherAccount;
    case "notFresh":
      return account_delete_not_fresh(provider);
    case "unreachable":
      return account_delete_unreachable(provider);
    case "throttled":
      return account_delete_throttled(alert.wait);
    case "incomplete":
      return t.deleteIncomplete;
    case "notConnected":
      return devices_text("not-connected");
    default:
      return t.deleteFailed;
  }
}
