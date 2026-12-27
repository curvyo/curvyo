// The add-ons a connector announced (`specs/qg91-machine-heads` criteria 42 to 44, 52, 54;
// `ux-notes.md` 14.2, 14.5, 14.6): the slot the link store keeps, what the session is told at Send,
// and the texts of the Connection group and the pause line.

/** One entry of `Addons.addons`. */
export interface AddonEntry {
  id: string;
  kind: string;
  flow: boolean;
  usable: boolean;
  cause?: string;
  /** What the connector last set it to, 0 to 100; left out while unknown (`specs/bkdk` S2-C12). */
  value?: number;
}

/** `Addons` as the connector pushes it. */
export interface AddonsMessage {
  type: "Addons";
  addons: AddonEntry[];
  end_failed?: { id: string; cause: string };
}

/** What a connection knows of the connector's add-ons; nothing is kept when it drops (HU32). */
export interface AddonsSlot {
  /** The last answer, `null` before one. */
  list: AddonEntry[] | null;
  /** The connector predates add-ons (it answered `GetAddons` with `UnknownType`). */
  unsupported: boolean;
  /** The last `end` call failed (criterion 54). */
  endFailed: { id: string; cause: string } | null;
}

export const NO_ADDONS: AddonsSlot = { list: null, unsupported: false, endFailed: null };

/** The slot of an `Addons` push. */
export function addonsOf(message: AddonsMessage): AddonsSlot {
  return { list: message.addons, unsupported: false, endFailed: message.end_failed ?? null };
}

/** What `set_connector_addons` takes: `""` unknown, `predates`, or the JSON list. */
export function addonsAnswer(slot: AddonsSlot): string {
  if (slot.unsupported) return "predates";
  return slot.list === null ? "" : JSON.stringify(slot.list);
}

/** "Hook missing", "Not owned by root", "Timed out", or the cause as the connector sent it. */
export function causeText(cause: string): string {
  switch (cause) {
    case "missing":
      return "Hook missing";
    case "not-root-owned":
      return "Not owned by root";
    case "writable":
      return "Writable by others";
    case "not-executable":
      return "Not executable";
    case "timed out":
      return "Timed out";
    default:
      return cause;
  }
}

/** The right side of an announced add-on's line: "Air pump, flow", "Air pump, on/off", the kind as
 * sent for one the app does not know. */
export function kindText(entry: AddonEntry): string {
  if (entry.kind === "switch") return "Switch, on/off";
  const kind = entry.kind === "air-pump" ? "Air pump" : entry.kind;
  return `${kind}, ${entry.flow ? "flow" : "on/off"}`;
}

/** What the pause and end-failure words call the add-on: its id for a switch ("relay"), else
 * "Air pump" (`specs/bkdk` ux-notes 7.8, 7.9). */
export function addonName(id: string, list: readonly AddonEntry[] | null = null): string {
  return list?.find((a) => a.id === id)?.kind === "switch" ? id : "Air pump";
}

/** The state line of a job paused for a hook: "Paused: Air pump hook failed (exit 1)",
 * "Paused: Air pump hook timed out", "Paused: relay hook failed (exit 1)" for a switch. */
export function pauseText(failure: { id: string; cause: string }, list: readonly AddonEntry[] | null = null): string {
  const name = addonName(failure.id, list);
  return failure.cause === "timed out" ? `Paused: ${name} hook timed out` : `Paused: ${name} hook failed (${failure.cause})`;
}

/** The end-failure line of an add-on: "Air pump hook failed at job end: check the pump", for a
 * switch "relay hook failed at job end" (no hint, ux-notes 7.8). */
export function endFailedText(id: string, list: readonly AddonEntry[] | null = null): string {
  const name = addonName(id, list);
  return name === "Air pump" ? `${name} hook failed at job end: check the pump` : `${name} hook failed at job end`;
}

/** The button that resumes a job paused for a hook without it: "Resume without the air pump",
 * "Resume without relay". */
export function resumeWithoutLabel(id: string, list: readonly AddonEntry[] | null = null): string {
  const name = addonName(id, list);
  return name === "Air pump" ? "Resume without the air pump" : `Resume without ${name}`;
}

/** The ids of the air pumps a connector announced, for the Hook strip. */
export function airPumpIds(slot: AddonsSlot): string[] {
  return (slot.list ?? []).filter((a) => a.kind === "air-pump").map((a) => a.id);
}
