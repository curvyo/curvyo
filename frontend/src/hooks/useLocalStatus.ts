// This computer's connector as its file and process say it, read while something shows it
// (`specs/0177` ux-notes 2).
import { useEffect, useSyncExternalStore } from "react";

import type { LocalView } from "@/lib/connectorLaunch";
import { createLocalStatus } from "@/lib/localStatus";
import { invoke, isTauri } from "@/platform/host";

/** How often it is read. */
const LOCAL_MS = 5000;

/** The one store: the Connectors section and every machine's form read it. */
export const localStatus = createLocalStatus(() => invoke<LocalView>("connector_local_status"));

/** Reads the file and the process now, for whatever shows them: a list was edited. */
export async function refreshLocalStatus(): Promise<void> {
  await localStatus.readAgain();
}

export function useLocalStatus(active: boolean): LocalView | null {
  const local = useSyncExternalStore(localStatus.subscribe, localStatus.get, localStatus.get);
  useEffect(() => {
    if (!isTauri || !active) return undefined;
    void localStatus.read();
    const timer = window.setInterval(() => void localStatus.read(), LOCAL_MS);
    return () => window.clearInterval(timer);
  }, [active]);
  return active ? local : null;
}
