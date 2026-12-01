// The Licences pane's state for the canvas area (`specs/0160-embroidery` `ux-notes.md` 24.2).
import { useCallback, useState, useSyncExternalStore } from "react";

import { licencesOpen, subscribeLicences } from "@/lib/licences";

/** The pane's state for the canvas area: open, its Full view and dragged split for the session. */
export function useLicencesPane(): {
  open: boolean;
  full: boolean;
  toggleFull: () => void;
  split: number | undefined;
  setSplit: (split: number | undefined) => void;
} {
  const open = useSyncExternalStore(subscribeLicences, licencesOpen, licencesOpen);
  const [full, setFull] = useState(false);
  const [split, setSplit] = useState<number | undefined>(undefined);
  const toggleFull = useCallback(() => setFull((on) => !on), []);
  return { open, full, toggleFull, split, setSplit };
}
