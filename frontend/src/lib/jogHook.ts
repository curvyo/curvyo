// The connector's own jog device in the Jog tab (`specs/3q0n-machine-setup-and-jog` slice 6, UX notes
// section 10): shown read-only while the connector's status says it is armed; arming happens at the
// connector with `curvyoctl jog arm` (S6-C7, S6-C8).
import type { StatusMessage } from "@/lib/connectorText";

/** The row's name. */
export const HOOK_NAME = "Jog device at the connector";

/** The footer's segment. */
export const HOOK_FOOTER = "Armed (hook)";

/** Whether the connector says its jog device is armed; only a paired connection says anything. */
export function hookArmed(status: StatusMessage | null, paired: boolean): boolean {
  return paired && status?.hook_armed === true;
}

/** The row's state line: "Armed (hook) at workshop-pi", the connector's name from identify. */
export function hookLine(connector: string | null): string {
  return connector === null || connector === "" ? HOOK_FOOTER : `${HOOK_FOOTER} at ${connector}`;
}

/** What a screen reader hears, once, when the state changes. */
export function hookAnnouncement(armed: boolean): string {
  return armed ? "The connector's jog device is armed" : "The connector's jog device is disarmed";
}
