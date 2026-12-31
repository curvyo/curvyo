// The connectors the Connectors section lists beside the enrolled ones (`specs/0177` ux-notes
// 2.1): those paired by address and this computer's, each read through one of its profiles.
import { useEffect, useReducer } from "react";

import type { AddressConnector } from "@/components/workbench/ConnectorAddressRow";
import { linkStore } from "@/hooks/useLinkEntry";
import { useLocalStatus } from "@/hooks/useLocalStatus";
import { type ProfileFacts, THIS_KEY, connectorKey, profilesOn, representative } from "@/lib/connectorViews";
import { isTauri } from "@/platform/host";

export interface Reader {
  connector: string;
  profileId: string;
  address: string;
}

export function useAddressConnectors(profiles: readonly ProfileFacts[]): { readers: Reader[]; connectors: AddressConnector[] } {
  const local = useLocalStatus(true);
  // Each change of an entry draws again; the entries themselves are read below.
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  useEffect(() => linkStore.subscribe(redraw), []);
  if (!isTauri) return { readers: [], connectors: [] };
  const keys = [...new Set(profiles.filter((p) => p.room === "").map(connectorKey))].filter((key) => key !== "");
  const hasFile = local !== null && (local.name !== "" || local.listed.length > 0);
  if (hasFile && !keys.includes(THIS_KEY)) keys.push(THIS_KEY);
  const readers: Reader[] = [];
  const connectors: AddressConnector[] = [];
  for (const key of keys) {
    const on = profilesOn(key, profiles);
    const heard = on.map((p) => linkStore.get(p.id).machines).find((m) => m !== null) ?? null;
    const through = representative(on, heard);
    const thisComputer = key === THIS_KEY;
    if (through) readers.push({ connector: key, profileId: through.id, address: through.address });
    const entry = linkStore.get(through?.id ?? "");
    if (entry.paired === null && !(thisComputer && hasFile)) continue;
    connectors.push({
      key,
      profileId: through?.id ?? "",
      address: through?.address ?? "",
      watched: through !== null && through.machineId !== null && (entry.machines?.some((m) => m.id === through.machineId) ?? false),
      thisComputer,
      local: thisComputer ? local : null,
      entry,
      profiles: on,
    });
  }
  return { readers, connectors };
}
