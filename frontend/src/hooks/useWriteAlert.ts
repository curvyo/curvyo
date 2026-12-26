// The alert under a field of a moved machine for the connector's answer to its write
// (`specs/bkdk` ux-notes 2.4): the sentence of `writeAlert`, which ends by itself after 3 s for
// "Changed by another owner" and "Not saved: Connection lost". The 3 s count from the time of the
// answer (`write.at_ms`), so a remount neither brings the alert back nor announces it again.
import { useEffect, useState } from "react";

import { type ConfigWrite, WRITE_ALERT_MS, writeAlert } from "@/lib/machineConfigLink";

/** The alert for `write` (the session's last write of the field), `null` when none stands. */
export function useWriteAlert(write: ConfigWrite | null): string | null {
  const [, tick] = useState(0);
  const timed = write?.state === "changed" || write?.state === "lost";
  const at = write?.at_ms ?? 0;
  useEffect(() => {
    if (!timed) return;
    const left = Math.max(0, WRITE_ALERT_MS - (Date.now() - at));
    const handle = window.setTimeout(() => tick((n) => n + 1), left + 1);
    return () => window.clearTimeout(handle);
  }, [at, timed]);
  return write === null ? null : writeAlert(write, Date.now() - write.at_ms);
}
