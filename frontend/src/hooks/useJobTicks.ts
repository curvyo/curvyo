import { useEffect, useRef } from "react";

import { IDLE_FRAMES, idleTick, StaleMarkTimer, staleMark, type JobTickSession } from "@/lib/jobTicks";
import { PictureWait } from "@/lib/pictureWait";

/** The app's one picture wait (`specs/cb8k-image-sharpen` criterion 30): the Adjustments group
 * defers and releases it, the ticks below wait for it. */
export const pictureWait = new PictureWait(
  (fire, ms) => window.setTimeout(fire, ms),
  (timer) => window.clearTimeout(timer),
);

/**
 * Works the active laser page's pending job, and a canvas look, one share per animation frame
 * after every sync (no frame is skipped), and 300 ms after the job became pending lets the views
 * write its times as "…" (UX notes P35); `syncRevision` restarts the frames after a command but
 * never re-arms the mark. A sync with nothing pending still looks for two frames: a canvas look
 * is queued by the next draw (`specs/cb8k` criterion 30). While the picture waits after a changed
 * adjustment, no frame runs; its end syncs.
 */
export function useJobTicks(
  getSession: () => JobTickSession | null,
  sync: () => void,
  syncRevision: number,
): void {
  const mark = useRef<StaleMarkTimer | null>(null);
  mark.current ??= new StaleMarkTimer(
    (fire, ms) => window.setTimeout(fire, ms),
    (timer) => window.clearTimeout(timer),
  );
  useEffect(() => pictureWait.onEnd(sync), [sync]);
  useEffect(() => {
    const timer = mark.current;
    const session = getSession();
    if (!session || pictureWait.waiting) return;
    if (session.job_pending()) {
      timer?.arm(() => {
        const current = getSession();
        if (current) staleMark(current, sync);
      });
    } else {
      timer?.reset();
    }
    let frame = 0;
    const idle = { left: IDLE_FRAMES };
    const tick = () => {
      const current = getSession();
      if (current && !pictureWait.waiting && idleTick(current, sync, idle)) frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [getSession, sync, syncRevision]);
  useEffect(() => () => mark.current?.reset(), []);
}
