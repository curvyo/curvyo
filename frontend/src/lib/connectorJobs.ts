// Which jobs run on the connector of this computer (`specs/0177` criterion 43): every machine its
// list shows running, else the one job a followed profile sees. No React and no `@/` import, so
// the tests load it without a bundler.
import { jobRuns } from "./connectorLaunch.ts";
import type { MachineSummary } from "./connectorText.ts";

export interface RunningJob {
  profileId: string;
  address: string;
  /** The machine to stop, `null` for the profile's own. */
  machineId: string | null;
  /** The machine's name when the connector has several. */
  name: string | null;
}

export function runningJobs(
  list: { profileId: string; address: string; machines: readonly MachineSummary[] } | null,
  followed: { profileId: string; address: string } | null,
): RunningJob[] {
  if (list === null) return followed === null ? [] : [{ ...followed, machineId: null, name: null }];
  return list.machines
    .filter((machine) => jobRuns(machine.state.name))
    .map((machine) => ({ profileId: list.profileId, address: list.address, machineId: machine.id, name: machine.name }));
}
