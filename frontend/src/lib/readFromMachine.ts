/**
 * Read from machine (`specs/0174` UX 2): what the host answers, the cause a button is greyed
 * for, the failure line and the numbers the session takes. Pure, so it is tested without a window.
 */
import type { LinkEntry } from "@/lib/connectorLink";
import type { ControllerSettings } from "@/lib/connectorText";

/** The host's answer to `connector_read_settings`. */
export type ReadAnswer =
  | { kind: "read"; settings: ControllerSettings }
  | { kind: "notAvailable"; why: "kind" | "oldConnector" | "maintenance" }
  | { kind: "refused"; message: string }
  | { kind: "failed"; message: string };

/** Job states in which a read is not offered (UX 2.1). */
const JOB_STATES = ["Receiving", "Ready", "AwaitingLocalStart", "Running", "Paused"];

/** Why Read from machine is greyed in place, `null` when it works. */
export function readCause(entry: LinkEntry): string | null {
  if (entry.link === "not_paired" || entry.link === "no_longer_paired") return "Not paired";
  if (entry.link === "key_changed" || entry.readError !== null || entry.lost) return "Connection lost";
  const controller = entry.controller;
  if (controller === null) return "No controller found";
  if (controller.dialect !== undefined && controller.dialect !== "gcode") return "Not available for this controller";
  if (controller.name !== "GRBL") return "Not available for this controller";
  if (entry.status !== null && JOB_STATES.includes(entry.status.state.name)) return "A job is running";
  return null;
}

/** The alert line of a refused or failed read; `null` for a read or a "not available" answer. */
export function refusalText(answer: ReadAnswer): string | null {
  switch (answer.kind) {
    case "refused":
      return "Not read: a job is running.";
    case "failed":
      return "Not read: no answer from the controller.";
    case "notAvailable":
      // An older connector: the button's own cause line cannot know it before the press.
      return answer.why === "oldConnector" ? "Not read: the connector is too old." : "Not read: not available for this controller.";
    case "read":
      return takesAny(answer.settings) ? null : "Not read: the controller reported no values this app uses.";
  }
}

/** Whether the read carries at least one of the seven values (LQ16). */
function takesAny(s: ControllerSettings): boolean {
  return (
    s.rapid?.x !== undefined ||
    s.rapid?.y !== undefined ||
    s.acceleration?.x !== undefined ||
    s.acceleration?.y !== undefined ||
    (s.laser_mode ?? null) !== null ||
    (s.s_max ?? null) !== null ||
    (s.travel ?? null) !== null
  );
}

/** The numbers the session takes, as the JSON `read_machine_of` reads. */
export function readJson(s: ControllerSettings): string {
  return JSON.stringify({
    rapid_x: s.rapid?.x,
    rapid_y: s.rapid?.y,
    acceleration_x: s.acceleration?.x,
    acceleration_y: s.acceleration?.y,
    laser_mode: s.laser_mode ?? undefined,
    s_max: s.s_max ?? undefined,
    travel: s.travel ?? undefined,
  });
}

/** The polite status after a good read (UX 2.2): every value the read set, in the order of 1.0. */
export function readStatusText(s: ControllerSettings): string {
  const pair = (a?: number, b?: number) => [a, b].filter((v) => v !== undefined).join(", ");
  const parts: string[] = [];
  const rapid = pair(s.rapid?.x, s.rapid?.y);
  if (rapid) parts.push(`Rapid ${rapid} mm/min`);
  const acceleration = pair(s.acceleration?.x, s.acceleration?.y);
  if (acceleration) parts.push(`Acceleration ${acceleration} mm/s²`);
  if (s.laser_mode !== null && s.laser_mode !== undefined) parts.push(`laser mode ${s.laser_mode ? "on" : "off"}`);
  if (s.s_max !== null && s.s_max !== undefined) parts.push(`max power ${s.s_max} S`);
  if (s.travel) parts.push(`work area ${s.travel[0]} x ${s.travel[1]} mm`);
  return `Read from machine: ${parts.join("; ")}.`;
}
