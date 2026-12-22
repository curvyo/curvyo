// The words of Start over and of the old cloud space, read from Rust
// (`curvyo-ui-core::start_over_text`, reused `account_text` for Delete old cloud space). No sentence
// is written here.

import type { NotStarted } from "@/lib/founding";
import type { Act, ActAlert } from "@/lib/freshActs";
import type { OldSpace } from "@/lib/startOver";
import {
  account_delete_not_fresh,
  account_delete_throttled,
  account_delete_unreachable,
  account_texts_json,
  devices_text,
  start_over_delete_confirm,
  start_over_full,
  start_over_not_fresh,
  start_over_not_started,
  start_over_old_space_tooltip,
  start_over_texts_json,
  start_over_throttled,
  start_over_unreachable,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface StartOverTexts {
  startOver: string;
  startOverConfirm: string;
  signInAndStartOver: string;
  otherAccount: string;
  incomplete: string;
  failed: string;
  startEmpty: string;
  startEmptyTooltip: string;
  starting: string;
  /** A return that came to a tab which is not the browser's device. */
  otherTab: string;
  oldSpace: string;
  deleteOldSpace: string;
  deleteOldFailed: string;
}

export function startOverTexts(): StartOverTexts {
  return JSON.parse(start_over_texts_json()) as StartOverTexts;
}

/** The sentence under an act for the outcome that changed nothing (or not all); `provider` is the
 * name of the provider of the signed-in session. Start over says "Nothing changed.", Delete old
 * cloud space reuses the "Nothing was deleted." sentences of Delete my account. */
export function actAlertText(act: Act, alert: ActAlert, provider: string): string {
  if (alert.kind === "notConnected") {
    return devices_text("not-connected");
  }
  if (act === "start-over") {
    const t = startOverTexts();
    switch (alert.kind) {
      case "otherAccount":
        return t.otherAccount;
      case "notFresh":
        return start_over_not_fresh(provider);
      case "unreachable":
        return start_over_unreachable(provider);
      case "throttled":
        return start_over_throttled(alert.wait);
      case "incomplete":
        return t.incomplete;
      case "full":
        return start_over_full(alert.hasOld);
      default:
        return t.failed;
    }
  }
  const t = JSON.parse(account_texts_json()) as { deleteOtherAccount: string; deleteIncomplete: string };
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
    default:
      return startOverTexts().deleteOldFailed;
  }
}

/** The line under the continuation when the new group could not be started. */
export function notStartedText(reason: NotStarted): string {
  return start_over_not_started(reason);
}

/** The Old cloud space row's tooltip, its day in this browser's zone. */
export function oldSpaceTooltip(old: OldSpace): string {
  return start_over_old_space_tooltip(old.rooms, old.groups.length, old.bytes, old.lastWrite, -new Date().getTimezoneOffset());
}

/** The sentence of Delete old cloud space. */
export function deleteOldConfirm(old: OldSpace): string {
  return start_over_delete_confirm(old.rooms, old.groups.length, old.bytes, old.backups);
}
