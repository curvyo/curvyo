// The Connectors row's state word (`specs/yccg-cloud` ux-notes 22.4's table; criteria 71, 76,
// 77, 82 to 84, 87, 117): which word line 2 reads for a link state, the connector's version and
// the last status the app read. No React and no `@/` import, so the tests load it without a
// bundler.
import type { CloudState } from "./connectorTransport.ts";

/** The machine states in which the connector holds, runs or pauses a job (D7: an offline
 * connector then reads "Connection lost", the app cannot tell a switched-off computer from a lost
 * link). */
export const HOLDS_A_JOB: ReadonlySet<string> = new Set(["Receiving", "Ready", "AwaitingLocalStart", "Running", "Paused"]);

const STATE_KEYS: Record<Exclude<CloudState, "ready">, string> = {
  notVerified: "not-verified-word",
  deleted: "deleted-word",
  enrolledElsewhere: "enrolled-elsewhere-word",
  ownerDisabled: "owner-disabled-word",
  lost: "connection-lost",
  offline: "offline-word",
  connecting: "connecting",
  removed: "removed-word",
  cloudTooOld: "cloud-too-old",
  connectorTooOld: "update-word",
};

/** The word key of line 2, or `null` for a reachable connector (the path line). `versionOk`
 * says whether a connector version meets the app's minimum (criterion 83). */
export function rowStateKey(state: CloudState, version: string, versionOk: (version: string) => boolean, lastStatus: string | null): string | null {
  if (state === "offline" && lastStatus !== null && HOLDS_A_JOB.has(lastStatus)) return STATE_KEYS.lost;
  if (state !== "ready") return STATE_KEYS[state];
  if (version !== "" && !versionOk(version)) return "update-word";
  return null;
}
