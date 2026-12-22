// A pressed row stays where it is on screen while the panel's content above it grows for a moment
// (`specs/yccg-cloud` c1 fix round 11, UX pass 9 N31): a workspace that opens above the cloud
// list pushes the list down by its tree, and a second press aimed at a row landed elsewhere.

/** How long a press keeps its row's place (ms). */
export const KEEP_PLACE_MS = 2000;

/** The nearest ancestor of `element` that scrolls vertically, or `null`. */
function scrollingPanel(element: HTMLElement): HTMLElement | null {
  let panel = element.parentElement;
  while (panel && !/(auto|scroll)/.test(getComputedStyle(panel).overflowY)) {
    panel = panel.parentElement;
  }
  return panel;
}

/** Keeps `element` at its present height in its scrolling panel whenever the panel's content
 * changes size within `ms`; the stop. */
export function keepPlace(element: HTMLElement, ms = KEEP_PLACE_MS): () => void {
  const panel = scrollingPanel(element);
  const content = panel?.firstElementChild;
  if (!panel || !content || typeof ResizeObserver === "undefined") {
    return () => undefined;
  }
  const top = element.getBoundingClientRect().top;
  const put = () => {
    if (!element.isConnected) {
      return;
    }
    const moved = element.getBoundingClientRect().top - top;
    if (Math.abs(moved) >= 1) {
      panel.scrollTop += moved;
    }
  };
  const sizes = new ResizeObserver(put);
  sizes.observe(content);
  // A press that comes between a change of the page and its next frame meets the row too (c1 fix
  // round 12): the change itself puts the row back.
  const changes = new MutationObserver(put);
  changes.observe(content, { childList: true, subtree: true });
  const stop = () => {
    sizes.disconnect();
    changes.disconnect();
  };
  const timer = window.setTimeout(stop, ms);
  return () => {
    window.clearTimeout(timer);
    stop();
  };
}
