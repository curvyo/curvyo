// The Machine pane's state for the canvas area (`specs/3q0n-machine-setup-and-jog` UX notes 0.2):
// open or not, for which profile, its Full view and dragged split for the session. It claims the
// canvas area's one side pane while open.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";

import { closeMachinePane, machinePaneState, subscribeMachinePane } from "@/lib/machinePaneStore";
import { claimPane, registerPaneCloser, releasePane } from "@/lib/sidePaneStore";

export interface MachinePaneApi {
  open: boolean;
  profileId: string | null;
  /** Opened by a key: the first control takes the focus. */
  byKey: boolean;
  full: boolean;
  toggleFull: () => void;
  split: number | undefined;
  setSplit: (split: number | undefined) => void;
  close: () => void;
}

export function useMachinePane(): MachinePaneApi {
  const state = useSyncExternalStore(subscribeMachinePane, machinePaneState, machinePaneState);
  const open = state.profileId !== null;
  const [full, setFull] = useState(false);
  const [split, setSplit] = useState<number | undefined>(undefined);
  const toggleFull = useCallback(() => setFull((on) => !on), []);
  useEffect(() => registerPaneCloser("machine-settings", closeMachinePane), []);
  useEffect(() => {
    if (open) claimPane("machine-settings");
    else releasePane("machine-settings");
  }, [open]);
  return { open, profileId: state.profileId, byKey: state.byKey, full, toggleFull, split, setSplit, close: closeMachinePane };
}
