// The same-cloud check of a restore whose record names a plain address (`specs/yccg-cloud`
// ux-notes 3.6, criterion 128): a device restored from its passkey holds no keyring yet, so the
// room probe has nothing to compare. What it can prove is that the typed server holds the same
// backup record: read again with the passkey's secret, it names the same room. The read creates
// nothing on the server (an empty one answers "unknown").

import type { BackupOutcome } from "@/lib/keyBackup";
import type { ProbeResult } from "@/lib/roomProbe";

/** The verdict of reading the backup at the typed address: `room` is the record's room as it was
 * first read; `null` is a read that could not run. */
export function backupProof(outcome: BackupOutcome | null, room: string): ProbeResult {
  if (!outcome) {
    return "unanswered";
  }
  if (outcome.kind === "read" && "room" in outcome) {
    return outcome.room === room ? "same-cloud" : "not-held";
  }
  return outcome.kind === "refused-unknown" ? "not-held" : "unanswered";
}
