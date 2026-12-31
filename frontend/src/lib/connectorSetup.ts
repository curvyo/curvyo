// The setup form of a connector on another computer (`specs/crx6-connector-three-ways` slice 1, UX
// notes sections 3 to 5): what the host answers, the words of the Apply slot, the causes that grey
// Apply and the failure line. The decision which form a viewer gets (editable, a member's text, a
// controller the form does not edit) is the host's (`setup_access` in `curvyo-connector-core`);
// this file only words it. No React and no `@/` import, so the tests load it without a bundler.

import { type Form, type HostSettings, type Issue, fileNameFor, formOf, startCause } from "./connectorLaunch.ts";
import { type LinkError, type MachineSummary, errorLine } from "./connectorText.ts";

/** One label and value of a text form. */
export interface SetupRow {
  label: string;
  value: string;
}

/** `SetupRead` of the host: what it read for a form. The page only hands it back with Apply, so a
 * change somebody else made in between is refused (`specs/0177` criterion 50). */
export type SetupRead = Readonly<Record<string, unknown>>;

/** A device a machine of the connector drives (`TakenDevice` of the core). */
export interface TakenDevice {
  id: string;
  name: string;
  ports: string[];
  network: [string, number] | null;
}

/** What a controller pick offers. */
export interface DeviceOffer {
  ports: string[];
  taken: TakenDevice[];
}

/** A machine as a list names it; the file of a stopped connector knows no state. */
export type ListedMachine = Pick<MachineSummary, "id" | "name" | "kind" | "spindle" | "fixed" | "waiting"> & Partial<Pick<MachineSummary, "state">>;

/** `SetupView` of the host. */
export type SetupView =
  | ({ kind: "form"; settings: HostSettings; from: SetupRead | null } & DeviceOffer)
  | { kind: "fixed"; settings: HostSettings; from: SetupRead; rows: SetupRow[]; line: string }
  | { kind: "text"; cause: "ownerNeeded" | "otherKind"; line: string; rows: SetupRow[] }
  | { kind: "absent" };

/** `SetupAnswer` of the host. */
export type SetupAnswer =
  | { kind: "shown"; view: SetupView }
  | { kind: "edited"; added: string | null; machines: ListedMachine[] | null }
  | ({ kind: "devices" } & DeviceOffer)
  | { kind: "refused"; field: string | null; text: string }
  | { kind: "busy"; text: string }
  | { kind: "changed" }
  | { kind: "ownerRequired" }
  | { kind: "maintenanceClosed" }
  | { kind: "failed"; error: LinkError };

/** What a connector in maintenance mode showed at Test (`TestAnswer::Maintenance`). */
export interface MaintenanceInfo {
  fingerprint: string;
  closesInS: number;
  ports: string[];
}

export const NOT_APPLIED = "Not applied";
export const NOT_SET_UP_YET = "Not set up yet";
export const NOT_CONNECTED = "Not connected";
export const WINDOW_CLOSED = "Setup window closed: restart the connector to open it again";
export const NO_ANSWER = "No answer from the connector in 10 s";
/** The connector refused an Apply because the values it started from are no longer current. */
export const SETUP_CHANGED = "The setup was changed meanwhile";
export const READ_FAILED = "Could not read the connector setup";

/** What the slot's state text says: nothing, "Not applied", or "Not set up yet" for a fresh connector. */
export function slotText(input: { maintenance: boolean; changed: boolean }): string {
  if (input.maintenance) return NOT_SET_UP_YET;
  return input.changed ? NOT_APPLIED : "";
}

/** Why Apply is greyed, `null` when it is not, in the order of the UX notes section 3: a lost link,
 * what the change waits for, then the first invalid row. */
export function applyCause(input: {
  issue: Issue | null;
  /** What the machine does that a change of its rows would disturb, in the core's words; empty for
   * nothing (`specs/0177` criterion 58). */
  wait: string;
  linkLost: boolean;
  /** Test answered maintenance mode with the setup window already closed (`specs/crx6` X19). */
  windowClosed?: boolean;
}): string | null {
  if (input.linkLost) return NOT_CONNECTED;
  if (input.windowClosed === true) return WINDOW_CLOSED;
  if (input.wait !== "") return input.wait;
  return input.issue === null ? null : startCause(input.issue);
}

/** Whether the maintenance answer says the setup window has closed (`closesInS` is 0, ADR 0071). */
export function windowClosedOf(info: MaintenanceInfo | null): boolean {
  return info !== null && info.closesInS <= 0;
}

/** The failure line under the slot: the press's own, else the closed window's words at once. */
export function failureShown(failure: string | null, windowClosed: boolean): string | null {
  return failure ?? (windowClosed ? WINDOW_CLOSED : null);
}

/** The draft after the setup was read again: a row that still equals the old baseline takes the
 * connector's new value, a row the maker touched keeps the draft. */
export function mergeDraft(draft: Form, oldBase: Form, newBase: Form): Form {
  const merged: Record<string, unknown> = { ...draft };
  for (const key of Object.keys(newBase) as (keyof Form)[]) {
    if (draft[key] === oldBase[key]) merged[key] = newBase[key];
  }
  return merged as unknown as Form;
}

/** The draft of a fixed machine: its frozen rows are the connector's, whatever was typed before the
 * mark was set; every other row keeps the draft (UX notes section 6). */
export function frozenFrom(draft: Form, base: Form): Form {
  const { name, machineKind, controller, port, host, networkPort, baud } = base;
  return { ...draft, name, machineKind, controller, port, host, networkPort, baud };
}

/** The rows a fixed machine's mark freezes at the connector's own computer: a refusal of one of
 * these cannot be pending behind the text rows. */
export const FROZEN_ISSUES: readonly Issue[] = ["baud", "serialPort", "networkHost", "networkPort"];

/** The form of this computer's Start group when its file is a fixed machine of a family the form
 * edits: the frozen values come from the file, every other row keeps the draft (display only, the
 * hub is the authority). */
export function withFileFrozen(form: Form, other: SetupView | null): Form {
  return other?.kind === "fixed" ? frozenFrom(form, formOf(other.settings)) : form;
}

const FIELD_NAMES: Record<string, string> = {
  name: "Name",
  "controller.port": "Port",
  "controller.host": "Host",
  "controller.baud": "Baud rate",
  "controller.homing_timeout_s": "Homing timeout",
  "controller.kind": "Controller",
  "controller.spindle": "Machine kind",
  require_home: "Require Home",
  log_level: "Log level",
};

/** The row a refused field names: the form row's label, or the field itself when it has no row. */
export function fieldLabel(field: string): string {
  return FIELD_NAMES[field] ?? field;
}

/** The issue row a refused field marks as invalid, `null` when it has no row. */
export function fieldIssue(field: string | null): Issue | null {
  switch (field) {
    case "name":
      return "name";
    case "controller.port":
      return "serialPort";
    case "controller.host":
      return "networkHost";
    case "controller.baud":
      return "baud";
    case "controller.homing_timeout_s":
      return "homingTimeout";
    default:
      return null;
  }
}

/** The failure line after a press that was not taken (UX notes section 3). */
export function failureText(answer: SetupAnswer): string | null {
  switch (answer.kind) {
    case "refused": {
      if (answer.field === null) return answer.text;
      const reason = answer.text.startsWith(`${answer.field}: `) ? answer.text.slice(answer.field.length + 2) : answer.text;
      return `${fieldLabel(answer.field)}: ${reason}`;
    }
    case "busy":
      return answer.text;
    case "changed":
      return SETUP_CHANGED;
    case "ownerRequired":
      // The form is read again and turns to the member view, whose line says it.
      return null;
    case "maintenanceClosed":
      return WINDOW_CLOSED;
    case "failed":
      return answer.error.kind === "timedOut" ? NO_ANSWER : errorLine(answer.error).text;
    case "shown":
    case "edited":
    case "devices":
      return null;
  }
}

/** The line when the setup could not be read at all. */
export function readFailureText(answer: SetupAnswer): string {
  const cause = failureText(answer);
  return cause === null ? READ_FAILED : `${READ_FAILED}: ${cause}`;
}

/** The first form of a connector in maintenance mode: the name the machine has, the kind its body
 * has and no controller yet (UX notes section 4). */
export function freshForm(base: Form, machineName: string): Form {
  return { ...base, name: fileNameFor(machineName) };
}
