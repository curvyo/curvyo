import { useEffect, useState } from "react";

/** A build that runs this long shows the busy look (`specs/0161` UX 24.1). */
const BUSY_AFTER_MS = 150;

/** Whether `building` has lasted `BUSY_AFTER_MS`: a short build shows no busy look. */
export function useBusy(building: boolean): boolean {
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!building) {
      setBusy(false);
      return undefined;
    }
    const timer = window.setTimeout(() => setBusy(true), BUSY_AFTER_MS);
    return () => window.clearTimeout(timer);
  }, [building]);
  return busy;
}
