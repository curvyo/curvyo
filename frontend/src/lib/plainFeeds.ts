// A CNC tool's Feeds block as one plain line. Pure, so the tests load it without a bundler.

import type { CncFeedRow } from "./cncView.ts";
import { plainValue } from "./machineFieldLines.ts";

/** The numbers of a Feeds block as plain lines (a built-in or a copy), worded as the Machines
 * tab words them: "Spindle 12,000 rpm" (UX review 2026-12 P1 2, R4). */
export function plainFeeds(kind: string, row: Partial<CncFeedRow>): string {
  const n = (value: number | undefined) => plainValue(String(value));
  const parts = [
    kind === "drill" ? null : `Feed ${n(row.feed_mm_min)} mm/min`,
    `Plunge ${n(row.plunge_mm_min)} mm/min`,
    `Spindle ${n(row.rpm)} rpm`,
    kind === "drill" ? null : `Step-down ${n(row.step_down_mm)} mm`,
  ];
  return parts.filter(Boolean).join(" · ");
}
