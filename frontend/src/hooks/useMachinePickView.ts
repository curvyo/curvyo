// The profile's Machine pick as the core decides it, from what the page holds of its connector
// (`specs/0177` ux-notes 5.1).
import { useSyncExternalStore } from "react";

import { linkStore } from "@/hooks/useLinkEntry";
import { connectorsStore } from "@/lib/cloudConnectors";
import { runsHere } from "@/lib/connectorListRows";
import type { ListedMachine } from "@/lib/connectorSetup";
import type { PickView } from "@/lib/machineRows";
import { type ProfileFacts, connectorKey, pickFacts, profilesOn } from "@/lib/connectorViews";
import { type LocalView, setupBlocked } from "@/lib/connectorLaunch";
import { connector_machine_pick } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface MachinePickModel {
  view: PickView;
  connector: string;
  held: boolean;
  /** The connector's machines, for a new one beside them. */
  listed: readonly ListedMachine[];
}

/** `null` until the connector's list was read; `local` is this computer's file, which also names
 * the machines of a stopped connector. */
export function useMachinePickView(profileId: string, profiles: readonly ProfileFacts[], local: LocalView | null = null): MachinePickModel | null {
  const entry = useSyncExternalStore(linkStore.subscribe, () => linkStore.get(profileId), () => linkStore.get(profileId));
  const cloud = useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const own = profiles.find((p) => p.id === profileId);
  if (!own) return null;
  // The list of this profile, else one another profile of the same connector has read.
  const others = profilesOn(connectorKey(own), profiles).map((p) => linkStore.get(p.id).machines);
  // A stopped connector is what its file says now: an edit of the list is there at once.
  const file = local !== null && local.name !== "" && !runsHere(local) ? local.listed : null;
  const listed =
    file ??
    entry.machines ??
    cloud.find((r) => r.room === own.room)?.machines ??
    others.find((m) => m !== null) ??
    (local && local.listed.length > 0 ? local.listed : null);
  if (listed === null) return null;
  const view = JSON.parse(connector_machine_pick(JSON.stringify(listed), JSON.stringify(pickFacts(profileId, profiles)))) as PickView;
  const connector = entry.paired?.connectorName || cloud.find((r) => r.room === own.room)?.label || local?.name || own.address;
  return { view, connector, listed, held: setupBlocked(entry.status?.state.name ?? "") };
}
