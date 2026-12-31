// What the page knows of a connector whose machine list it shows, for the core to decide which
// acts its rows offer (`specs/0177` UX notes 2.5, 2.6). No React and no `@/` import, so the tests
// load it without a bundler.
import type { ConnectorRow } from "./cloudConnectors.ts";
import type { LinkEntry } from "./connectorLink.ts";
import type { LocalView } from "./connectorLaunch.ts";
import type { ListedMachine } from "./connectorSetup.ts";
import type { ProfileFacts } from "./connectorViews.ts";

/** `ListFacts` of the core. */
export interface ListFacts {
  /** `null`: this app has no pairing. */
  owner: boolean | null;
  browser: boolean;
  cloud: boolean;
  reachable: boolean;
}

/** `ListControls` of the core. */
export interface ListControls {
  add: boolean;
  addCause?: string;
  line?: string;
  rows: { slot: "trash" | "lock" | "empty"; cause?: string; rename: boolean }[];
}

/** Whether this computer's connector runs, started here or elsewhere. */
export const runsHere = (local: LocalView): boolean => local.status.kind === "running" || local.status.kind === "ownerNeeded";

/** The facts of a connector reached by address, or of this computer's with its `local` status. */
export function addressFacts(entry: Pick<LinkEntry, "session" | "live">, local: LocalView | null): ListFacts {
  const base = { browser: false, cloud: false };
  // Its file takes the edit, and one this app started has it for an owner.
  if (local !== null && !runsHere(local)) return { ...base, owner: true, reachable: true };
  const role = entry.session === null ? null : entry.session.role === "Owner";
  if (local !== null) return { ...base, owner: local.status.kind === "running" ? true : role, reachable: true };
  return { ...base, owner: role, reachable: entry.live };
}

/** A connector as this app reaches it by address; `local` for this computer's. */
interface Reached {
  entry: Pick<LinkEntry, "session" | "live" | "machines">;
  local: LocalView | null;
}

/** Its machines as they are known now: the running connector's list; without a connection this
 * computer's file, which a Start may just have written, or the last list without its states. */
export function machinesOf({ entry, local }: Reached): readonly ListedMachine[] {
  if (local !== null && (!runsHere(local) || !entry.live)) return local.listed;
  if (entry.machines === null) return local?.listed ?? [];
  if (entry.live) return entry.machines;
  return entry.machines.map(({ id, name, kind, spindle, fixed, waiting }) => ({ id, name, kind, spindle, fixed, waiting }));
}

/** The list of an enrolled connector. Where this app also has it by address (`twin`), that way
 * carries the list and its edits, also while this computer's connector is stopped; else the
 * cloud's, to see only. `null`: nothing is known. */
export function enrolledList(
  row: Pick<ConnectorRow, "state" | "machines" | "role">,
  twin: Reached | null,
  browser: boolean,
): { machines: readonly ListedMachine[]; facts: ListFacts; byAddress: boolean } | null {
  if (twin !== null && (twin.local !== null || (twin.entry.live && twin.entry.machines !== null))) {
    return { machines: machinesOf(twin), facts: addressFacts(twin.entry, twin.local), byAddress: true };
  }
  if (row.state !== "ready" || row.machines === null) return null;
  return { machines: row.machines, facts: { owner: row.role === null ? null : row.role === "Owner", browser, cloud: true, reachable: true }, byAddress: false };
}

/** What of the app's own machines counts for "Add to my machines" (`MineFacts` of the core). */
export function mineFacts(on: readonly ProfileFacts[], families: readonly string[]): { bound: string[]; open: boolean; families: readonly string[] } {
  return {
    bound: on.flatMap((p) => (p.machineId === null ? [] : [p.machineId])),
    open: on.some((p) => p.machineId === null),
    families,
  };
}

/** What Forget pairing says before its second press: `count` machines of the app share the pairing. */
export function forgetArmedName(connector: string, count: number): string {
  const need = count === 1 ? "1 machine needs" : `${count} machines need`;
  return `Press again to forget the pairing with ${connector}. ${need} a new code; a running job goes on.`;
}
