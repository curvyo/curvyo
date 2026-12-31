// Focus that a form loses because its rows change under it goes to a place that stays
// (`specs/0177` UX notes 6.1): it never falls to the page.
import { useEffect, useRef } from "react";

/** The capture props of the rows' wrapper. When `shape` changes and the focused control went with
 * it, `keep` takes the focus. A removed control fires no blur, so a flag still says it was here. */
export function useFocusKeeper(shape: string, keep: () => void): { onFocusCapture: () => void; onBlurCapture: () => void } {
  const inside = useRef(false);
  const seen = useRef(shape);
  const keepRef = useRef(keep);
  keepRef.current = keep;
  useEffect(() => {
    if (seen.current === shape) return;
    seen.current = shape;
    if (inside.current && document.activeElement === document.body) {
      inside.current = false;
      keepRef.current();
    }
  }, [shape]);
  return { onFocusCapture: () => (inside.current = true), onBlurCapture: () => (inside.current = false) };
}
