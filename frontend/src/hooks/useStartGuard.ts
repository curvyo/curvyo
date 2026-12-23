import { useEffect, useRef } from "react";

import { continueFlow } from "@/lib/continueFlow";
import { entryLine, entryPoints, flowHolds } from "@/lib/continueJob";
import { type ListEntry } from "@/lib/jobList";

/**
 * The 400 ms guard of the Continue action (`sendArm.ts`) and the entries the connector offers: when they
 * change under an open bar the chosen line stays (not its index) and the guard starts again. Returns the
 * time the action was enabled, `null` while it waits for a cause.
 */
export function useStartGuard(row: ListEntry | undefined, back: number, cause: string | null) {
  const enabledAt = useRef<number | null>(null);
  const pointsKey =
    row === undefined
      ? ""
      : entryPoints(row)
          .map((p) => p.line)
          .join(",");
  const previousKey = useRef(pointsKey);
  const chosenLine = useRef<number | null>(null);
  useEffect(() => {
    if (previousKey.current === pointsKey) return;
    previousKey.current = pointsKey;
    if (row === undefined || chosenLine.current === null) return;
    const at = entryPoints(row).findIndex((p) => p.line === chosenLine.current);
    continueFlow.setBack(Math.max(0, at));
  }, [pointsKey]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    chosenLine.current = row === undefined || !flowHolds(row) ? null : entryLine(row, back);
  });
  useEffect(() => {
    enabledAt.current = cause === null ? performance.now() : null;
  }, [cause, pointsKey]);
  return enabledAt;
}
