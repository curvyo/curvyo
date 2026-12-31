// The form of a connector that runs on this computer: read and applied while it goes on
// (`specs/0177` criteria 52, 58, 59). `withMachine` in `connectorMachine.ts` adds the machine.

import type { HostSettings } from "@/lib/connectorLaunch";
import type { SetupAnswer, SetupRead } from "@/lib/connectorSetup";
import { invoke } from "@/platform/host";

export function readLocalSetup(profileId: string): Promise<SetupAnswer> {
  return invoke<SetupAnswer>("connector_local_setup_read", { profileId });
}

/** `from` is the `from` of the view the form shows. */
export function applyLocalSetup(profileId: string, from: SetupRead, settings: HostSettings): Promise<SetupAnswer> {
  return invoke<SetupAnswer>("connector_local_setup_apply", { profileId, from, settings });
}
