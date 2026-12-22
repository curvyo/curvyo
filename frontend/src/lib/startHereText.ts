// The words of Start in this browser, read from Rust (`curvyo-ui-core::start_here_text`, and what
// it shares with Start over). No sentence is written here.

import type { ActAlert } from "@/lib/freshActs";
import type { NotStarted } from "@/lib/founding";
import { type Slot, firstOf } from "@/lib/startHere";
import {
  devices_text,
  start_here_not_fresh,
  start_here_not_started,
  start_here_other_account,
  start_here_texts_json,
  start_here_unreachable,
  start_over_full,
  start_over_throttled,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface StartHereTexts {
  startHere: string;
  tooltip: string;
  incomplete: string;
  failed: string;
  /** A return that came to a tab which is not the browser's device. */
  otherTab: string;
  alreadyStarted: string;
  /** Why New workspace and Add device are greyed while the action is offered. */
  first: string;
  /** The same while Restore my devices stands there. */
  restoreFirst: string;
}

export function startHereTexts(): StartHereTexts {
  return JSON.parse(start_here_texts_json()) as StartHereTexts;
}

/** What the greyed New workspace and Add device name as the control to press first, or `""`. */
export function firstText(slot: Slot): string {
  const first = firstOf(slot);
  if (first === "") {
    return "";
  }
  return first === "restore" ? startHereTexts().restoreFirst : startHereTexts().first;
}

/** The sentence of an outcome that changed nothing; `provider` and `name` are the signed-in
 * session's. */
export function hereAlertText(alert: ActAlert, provider: string, name: string): string {
  switch (alert.kind) {
    case "notConnected":
      return devices_text("not-connected");
    case "otherAccount":
      return start_here_other_account(name);
    case "notFresh":
      return start_here_not_fresh(provider);
    case "unreachable":
      return start_here_unreachable(provider);
    case "throttled":
      return start_over_throttled(alert.wait);
    case "incomplete":
      return startHereTexts().incomplete;
    case "full":
      return start_over_full(alert.hasOld);
    default:
      return startHereTexts().failed;
  }
}

/** The line when the device group could not be started. */
export function hereNotStartedText(reason: NotStarted): string {
  return start_here_not_started(reason);
}
