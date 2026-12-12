// The maintenance tasks of one machine and the badge over all of them
// (`specs/zxzg-machine-maintenance` MM6): live where a reader watches the connector, the last
// known state kept on this device elsewhere. The page never recomputes `due`.
import { useEffect, useSyncExternalStore } from "react";

import { linkStore, useLinkEntry } from "@/hooks/useLinkEntry";
import { type LinkEntry } from "@/lib/connectorLink";
import { rememberSeen, seenOf } from "@/lib/serviceSeen";
import {
  type DueMachine,
  type ServiceView,
  dueOf,
  dueTotal,
  serviceViewOf,
} from "@/lib/serviceState";
import type { MachinesView } from "@/lib/machinesView";
import { isTauri } from "@/platform/host";

/** The machines whose tasks the strip counts: a maker's machines with a connector address. */
export function connectorRows(view: MachinesView | null): { id: string; address: string }[] {
  return (view?.sections ?? [])
    .filter((section) => section.maintenance)
    .flatMap((section) => section.rows)
    .filter((row) => !row.builtin && row.connection !== null && row.connection.connector_address.trim() !== "")
    .map((row) => ({ id: row.id, address: row.connection?.connector_address.trim() ?? "" }));
}

/** The Maintenance section's view of machine `profileId`; reading it counts as a reader of the
 * connector while `active`. */
export function useServiceView(profileId: string, address: string, active: boolean): { view: ServiceView; entry: LinkEntry } {
  const entry = useLinkEntry(profileId, address, active, true);
  const { service, paired } = entry;
  useEffect(() => {
    if (service.live && service.tasks !== null && paired !== null) {
      rememberSeen(profileId, paired.fingerprint, service.tasks, new Date().toISOString());
    }
  }, [profileId, service, paired]);
  const known = seenOf(profileId);
  const view = serviceViewOf({
    desktop: isTauri,
    slot: service,
    seen: known?.seen ?? null,
    role: entry.session?.role ?? null,
  });
  return { view, entry };
}

function countOf(rows: { id: string }[]): number {
  const machines: DueMachine[] = rows.map(({ id }) => {
    const entry = linkStore.get(id);
    const known = seenOf(id);
    const live = entry.service.tasks !== null;
    return {
      id,
      fingerprint: entry.paired?.fingerprint ?? known?.fingerprint ?? null,
      tasks: live ? entry.service.tasks : (known?.seen.tasks ?? null),
    };
  });
  return dueTotal(machines);
}

/** The number of due tasks over every machine this app knows, for the Machines tab's badge. */
export function useMachinesDue(view: MachinesView | null): number {
  const rows = connectorRows(view);
  const snapshot = () => (isTauri ? countOf(rows) : 0);
  return useSyncExternalStore(linkStore.subscribe, snapshot, snapshot);
}

export { dueOf };
