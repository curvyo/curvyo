// What the Machines tab's Connectors section and the Machine pick need to know of the profiles:
// which of them are on one connector, who uses which machine (`specs/0177` UX notes 2, 5, 9). The
// rows, texts and causes themselves are decided in `curvyo-connector-core`. No React and no `@/`
// import, so the tests load it without a bundler.
import { DEFAULT_LISTEN_PORT, isThisComputer } from "./connectorLaunch.ts";
import type { MachineSummary } from "./connectorText.ts";

/** What one profile says of its connector. */
export interface ProfileFacts {
  id: string;
  name: string;
  /** The Connector address of its record, trimmed. */
  address: string;
  /** The machine id its record holds, `null` for none. */
  machineId: string | null;
  /** The enrolled connector's room it is bound to, empty for none. */
  room: string;
}

/** What a connector is called: what the pairing says, else the file's name, else the address. */
export function connectorDisplayName(paired: string | undefined, local: string | undefined, address: string): string {
  return paired || local || address;
}

/** The key of this computer's connector. */
export const THIS_KEY = "this";

/** Which connector a profile is on: its room, else its address (`127.0.0.1` and `localhost` are
 * this computer's, a missing port is the default one); empty for none. */
export function connectorKey(profile: Pick<ProfileFacts, "address" | "room">): string {
  if (profile.room !== "") return `room:${profile.room}`;
  const address = profile.address.trim().toLowerCase();
  if (address === "") return "";
  if (isThisComputer(address)) return THIS_KEY;
  return /:\d+$/.test(address) ? address : `${address}:${DEFAULT_LISTEN_PORT}`;
}

/** The profiles on the connector `key`. */
export function profilesOn(key: string, profiles: readonly ProfileFacts[]): ProfileFacts[] {
  return key === "" ? [] : profiles.filter((p) => connectorKey(p) === key);
}

/** What the pick of `profileId` is decided from (the core's `PickFacts`). */
export function pickFacts(profileId: string, profiles: readonly ProfileFacts[]): { held: string | null; othersHold: boolean; usedBy: Record<string, string> } {
  const own = profiles.find((p) => p.id === profileId);
  const others = own ? profilesOn(connectorKey(own), profiles).filter((p) => p.id !== profileId) : [];
  const usedBy: Record<string, string> = {};
  for (const other of others) {
    if (other.machineId === null) continue;
    usedBy[other.machineId] = usedBy[other.machineId] === undefined ? other.name : `${usedBy[other.machineId]}, ${other.name}`;
  }
  return { held: own?.machineId ?? null, othersHold: others.some((p) => p.machineId !== null), usedBy };
}

/** The name of the machine `id` when its connector has several (one machine is never named,
 * `specs/0177` UX notes 1), else `null`. */
export function machineNamed(machines: readonly MachineSummary[] | null, id: string | null): string | null {
  if (machines === null || machines.length < 2) return null;
  return machines.find((m) => m.id === id)?.name ?? null;
}

/** The profile a connector is read through: one whose machine the connector lists, else the
 * first. */
export function representative(profiles: readonly ProfileFacts[], machines: readonly MachineSummary[] | null): ProfileFacts | null {
  return profiles.find((p) => p.machineId !== null && (machines === null || machines.some((m) => m.id === p.machineId))) ?? profiles[0] ?? null;
}
