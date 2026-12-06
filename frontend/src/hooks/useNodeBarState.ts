import { useMemo } from "react";

import type { WasmSession } from "@/lib/editorSession";

/** What the Node and Select bars read from the session with every sync: the Divide into value
 * and whether Clean up is shown (`0172` criteria 85, 87). */
export function useNodeBarState(getSession: () => WasmSession | null, syncRevision: number): { divideParts: number; cleanUpShown: boolean; cornerRoundAvailable: boolean } {
  return useMemo(() => {
    void syncRevision;
    const session = getSession();
    return { divideParts: session?.node_divide_parts() ?? 2, cleanUpShown: session?.clean_up_available() ?? false, cornerRoundAvailable: session?.corner_round_available() ?? false };
  }, [getSession, syncRevision]);
}
