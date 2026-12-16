// The queue of the canvas notices that tell what happened to the group while a device was away
// or busy: a device added or removed, "Back online." (b4a UX fourth pass, M7). Such a notice
// never replaces another of its kind: each one waits and is shown its full time. Every other
// notice (undo, refusals, alerts) replaces what is on screen, as before.

/** A line of the queue. */
export interface QueuedLine {
  text: string;
  ms: number;
}

/** What the slot shows now and what waits. */
export interface NoticeQueue {
  /** The queued line on screen (not any other notice) and when it ends (ms clock), or `null`. */
  current: { until: number } | null;
  waiting: QueuedLine[];
}

export const EMPTY_QUEUE: NoticeQueue = { current: null, waiting: [] };

/** A queued line arrives at `now`: `show` is the line to put on screen now, else it waits. */
export function offerLine(queue: NoticeQueue, line: QueuedLine, now: number): { queue: NoticeQueue; show: QueuedLine | null } {
  if ((queue.current !== null && now < queue.current.until) || queue.waiting.length > 0) {
    return { queue: { ...queue, waiting: [...queue.waiting, line] }, show: null };
  }
  return { queue: { current: { until: now + line.ms }, waiting: queue.waiting }, show: line };
}

/** Something other than a queued line took the slot at `now`: what waits is shown after it. */
export function otherTookSlot(queue: NoticeQueue): NoticeQueue {
  return { ...queue, current: null };
}

/** The line on screen ended at `now`: the next waiting line, if any, is shown. */
export function lineEnded(queue: NoticeQueue, now: number): { queue: NoticeQueue; show: QueuedLine | null } {
  const [next, ...rest] = queue.waiting;
  if (next === undefined) {
    return { queue: { current: null, waiting: [] }, show: null };
  }
  return { queue: { current: { until: now + next.ms }, waiting: rest }, show: next };
}
