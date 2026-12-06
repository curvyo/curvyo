import { useEffect, useRef } from "react";

/** The window event the key handler sends when Enter on the canvas should apply the open bar. */
export const APPLY_BAR_EVENT = "curvyo-apply-bar";

/** Asks the open operation bar to apply (Enter on the canvas, `0172` UX notes 6.1). */
export function requestBarApply(): void {
  window.dispatchEvent(new Event(APPLY_BAR_EVENT));
}

/** Runs the newest `apply` when the canvas asks the open bar to apply. */
export function useApplyBarKey(apply: () => void): void {
  const latest = useRef(apply);
  useEffect(() => {
    latest.current = apply;
  });
  useEffect(() => {
    const onApply = () => latest.current();
    window.addEventListener(APPLY_BAR_EVENT, onApply);
    return () => window.removeEventListener(APPLY_BAR_EVENT, onApply);
  }, []);
}
