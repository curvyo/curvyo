// The head ring on a shifted or turned job (`specs/x0k2-continue-job` ux-notes 6, X37): the ring is drawn
// through the inverse of the entry's map, so it sits on the design where the head stands on the
// workpiece. The map is `m' = R m + t` in the machine's frame; the text's machine place is its work
// place plus the work offset the job ran with. Pure, so the tests load it without a bundler.
import { type StatusMessage } from "./connectorText.ts";
import { type Flow } from "./continueJob.ts";
import { workpieceState } from "./continueStart.ts";
import { confirmShift, pairMap, pairWork, workpieceStep } from "./continueWorkpiece.ts";
import { type JobListMessage, type ListEntry } from "./jobList.ts";

/** A rigid map of the machine's XY plane with the frame the job's text ran in. */
export interface RingMap {
  cos: number;
  sin: number;
  /** The translation `t`. */
  shift: [number, number];
  /** The work offset's XY the job ran with. */
  runOffset: [number, number];
}

/** The map `m' = R m + t` two confirmed points make: the turn about their midpoints, then the move. */
export function pairTurn(then: [[number, number], [number, number]], now: [[number, number], [number, number]]): { cos: number; sin: number; shift: [number, number] } | null {
  const a: [number, number] = [then[1][0] - then[0][0], then[1][1] - then[0][1]];
  const b: [number, number] = [now[1][0] - now[0][0], now[1][1] - now[0][1]];
  // oxlint-disable-next-line no-restricted-properties -- the size of a drawn ring, nothing is stored
  const norm = Math.hypot(a[0], a[1]) * Math.hypot(b[0], b[1]);
  if (norm === 0) return null;
  const map = pairMap(then, now);
  const dropped = "degrees" in map && map.degrees === 0;
  const cos = dropped ? 1 : (a[0] * b[0] + a[1] * b[1]) / norm;
  const sin = dropped ? 0 : (a[0] * b[1] - a[1] * b[0]) / norm;
  const mid = (p: [[number, number], [number, number]], i: number) => (p[0][i] + p[1][i]) / 2;
  const mp: [number, number] = [mid(then, 0), mid(then, 1)];
  return { cos, sin, shift: [mid(now, 0) - (cos * mp[0] - sin * mp[1]), mid(now, 1) - (sin * mp[0] + cos * mp[1])] };
}

/** The map a row keeps with its entry, `null` for none or while the frame is unknown. */
export function rowMap(row: ListEntry): RingMap | null {
  if (row.turn == null || row.run_offset == null) return null;
  return { cos: row.turn.turn?.cos ?? 1, sin: row.turn.turn?.sin ?? 0, shift: row.turn.shift, runOffset: row.run_offset };
}

/** The head's place in the design's work coordinates through the inverse of `map`; `null` while the
 * status has no machine position. */
export function throughInverse(status: StatusMessage | null | undefined, map: RingMap): { x: number; y: number } | null {
  const head = status?.machine_position ?? null;
  if (head === null) return null;
  const dx = head[0] - map.shift[0];
  const dy = head[1] - map.shift[1];
  return { x: map.cos * dx + map.sin * dy - map.runOffset[0], y: -map.sin * dx + map.cos * dy - map.runOffset[1] };
}

/** The map the open flow's confirm makes (or the row keeps), else the map of the job that runs. */
export function activeMap(list: JobListMessage | null, flow: Flow | null): RingMap | null {
  const row = flow === null ? undefined : (list?.waiting ?? []).find((e) => e.job_id === flow.jobId);
  if (flow !== null && row !== undefined) {
    const state = workpieceState(row, flow);
    const step = workpieceStep(row, flow.mill, state);
    if (step?.kind === "reference" && step.state === "confirmed" && row.run_offset != null) {
      const confirm = state.confirm;
      const pair = pairWork(row);
      if (pair !== null && confirm.at !== null && confirm.second != null && row.references != null) {
        const [first, second] = row.references;
        const turn = first == null || second == null ? null : pairTurn([first, second], [confirm.at, confirm.second]);
        return turn === null ? null : { ...turn, runOffset: row.run_offset };
      }
      const shift = confirm.at === null ? null : confirmShift(row, confirm.at);
      return shift === null ? null : { cos: 1, sin: 0, shift, runOffset: row.run_offset };
    }
    return step?.state === "in_place" ? rowMap(row) : null;
  }
  const running = list?.current ?? null;
  return running === null ? null : rowMap(running);
}
