// The kept workspaces of this browser (`<id>|k`, `specs/yccg-cloud` criterion 53) read into the
// page's kept set once, before any background link starts (ux-notes 20.13 A2). Moved out of
// `useSyncedWorkspaces.ts` unchanged (c2 stage 3 leftovers).

import { type MutableRefObject, useEffect, useRef, useState } from "react";

import { keptHere } from "@/lib/subsetStart";
import { keptIds } from "@/platform/browserStreams";
import { isTauri } from "@/platform/host";

/** Whether the kept set is loaded (always on the desktop), as a ref the timers read. */
export function useKeptLoaded(): MutableRefObject<boolean> {
  const [keptLoaded, setKeptLoaded] = useState(isTauri);
  useEffect(() => {
    if (isTauri) {
      return;
    }
    void keptIds()
      .then((ids) => keptHere.load(ids))
      .catch(() => undefined)
      .finally(() => setKeptLoaded(true));
  }, []);
  const keptLoadedRef = useRef(keptLoaded);
  useEffect(() => {
    keptLoadedRef.current = keptLoaded;
  }, [keptLoaded]);
  return keptLoadedRef;
}
