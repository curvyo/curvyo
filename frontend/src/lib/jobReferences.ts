// The Jog tab's "Job references" rows (`specs/x0k2-continue-job` ux-notes 18.1, criterion 27): which job
// they belong to, their words and what greys them. Pure, so the tests load it without a bundler; the
// link entry is the only input.
import { type LinkEntry } from "./connectorLink.ts";
import { type ListEntry, firstWaiting } from "./jobList.ts";
import { confirmCause, mmShown } from "./continueWorkpiece.ts";
import { cutMiddle } from "./cutMiddle.ts";

/** The connector's answer to a message it does not know (an older connector, adrs X15). */
export const UNKNOWN_TYPE = "UnknownType";

/** The job Start would start next that has not started: the held job in Ready, else the first waiting
 * row. `null` when there is none (ux-notes 18.1 "When it shows"). */
export function referenceJob(entry: LinkEntry): ListEntry | null {
  const list = entry.jobList;
  if (list === null) return null;
  if (list.current !== null && entry.status?.state.name === "Ready") return list.current;
  return firstWaiting(list);
}

/** The name cut in the middle to keep the caption on one line. */
export function middleCut(name: string, max = 24): string {
  return cutMiddle(name, max);
}

/** "Job references · box.gcode · machine coordinates". */
export function referenceCaption(row: ListEntry): string {
  return `Job references · ${middleCut(row.name)} · machine coordinates`;
}

/** One row of the group. */
export interface ReferenceRow {
  index: 1 | 2;
  name: string;
  /** "X 40.000 Y 60.000", or `null` while not set. */
  coords: string | null;
}

/** The two rows of `row`: the stored machine XY, or "not set". */
export function referenceRows(row: ListEntry): ReferenceRow[] {
  const refs = row.references ?? [];
  return ([1, 2] as const).map((index) => {
    const at = refs[index - 1] ?? null;
    return {
      index,
      name: `Reference ${index}`,
      coords: at === null ? null : `X ${mmShown(at[0])} Y ${mmShown(at[1])}`,
    };
  });
}

/** Why Set waits: the Take head position causes ("Machine is moving", "Controller state: <word>", "No position
 * from the machine", "Connection lost"; ux-notes 18.1). A press that waits for its answer is no cause. */
export function referenceCause(entry: LinkEntry): string | null {
  return entry.lost ? "Connection lost" : confirmCause(entry.status);
}
