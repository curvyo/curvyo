import { useEffect, useMemo, useRef, useSyncExternalStore } from "react";

import type { FramePage } from "@/hooks/useFramePage";
import { type DragView, continueDrag, isHandle } from "@/lib/continueDrag";
import { continueFlow } from "@/lib/continueFlow";
import { entryPoints } from "@/lib/continueJob";
import type { ListEntry } from "@/lib/jobList";

/**
 * Binds the Continue bar's entry to the ring's drag (`specs/x0k2-continue-job` adrs X18, ux-notes 6): the page
 * places the connector's entry points, the drag moves the flow's entry to the point it snaps to. Returns the
 * drag's view for the bar.
 */
export function useContinueDrag({
  frame,
  row,
  back,
  mill,
  onMachinePage,
  waiting,
  sending,
}: {
  frame: FramePage;
  row: ListEntry | undefined;
  back: number;
  mill: boolean;
  onMachinePage: boolean;
  /** The entry waits at a tool change: Earlier and Later are greyed, so the ring is no handle (X30, X44). */
  waiting: boolean;
  /** The line is on its way: the entry stays where it is. */
  sending: boolean;
}): DragView {
  const points = row === undefined ? [] : entryPoints(row);
  const key = points.map((p) => `${p.at[0]},${p.at[1]}`).join("|");
  const { place, ringScreen, pageId } = frame;
  const placed = useMemo(
    () => place(points.flatMap((p) => [p.at[0], p.at[1]])),
    [key, place, pageId], // eslint-disable-line react-hooks/exhaustive-deps
  );
  const handle = isHandle({ mill, onMachinePage, waiting, sending, placed });
  const latest = useRef({ placed, back, handle });
  useEffect(() => {
    latest.current = { placed, back, handle };
  });
  // Bound again when the ring stops or starts being a handle (the cursor and the accent follow) and when the
  // list changes (a drag under way ends, so Escape never restores an index of the old list).
  useEffect(
    () =>
      continueDrag.bind({
        enabled: () => latest.current.handle,
        ringScreen,
        placed: () => latest.current.placed,
        back: () => latest.current.back,
        setBack: (next) => continueFlow.setBack(next),
      }),
    [handle, ringScreen, key],
  );
  return useSyncExternalStore(continueDrag.subscribe, continueDrag.view);
}
