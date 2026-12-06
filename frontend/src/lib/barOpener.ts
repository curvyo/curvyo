/**
 * Where the focus goes when an operation bar closes (`0172` UX notes 6.1): back to the opener
 * button when the bar was opened from the keyboard on that button, otherwise to the canvas. The
 * Node or Select bar is replaced while the operation bar is open, so the opener is remembered by
 * its accessible name and looked up again after the close.
 */

/** Marks the operation bars, so a press inside one never counts as an opener. */
const BAR_SELECTOR = "[data-simplify-bar], [data-smart-simplify-bar], [data-remove-small-bar], [data-round-corners-bar]";

/** The name of the button a keyboard press opened a bar from, `null` after any other press. */
let opener: string | null = null;

/**
 * The opener a click leaves behind: the button's name when the click came from the keyboard
 * (`detail` 0) and not from inside an operation bar, else `null`.
 */
export function openerFromClick(detail: number, label: string | null, insideBar: boolean): string | null {
  return detail === 0 && label !== null && label !== "" && !insideBar ? label : null;
}

/** Follows every click, so the newest button press is the one remembered. */
export function trackBarOpener(): () => void {
  const onClick = (event: MouseEvent) => {
    const target = event.target instanceof Element ? event.target : null;
    const button = target?.closest("button");
    if (!button) return;
    opener = openerFromClick(event.detail, button.getAttribute("aria-label"), button.closest(BAR_SELECTOR) !== null);
  };
  window.addEventListener("click", onClick, true);
  return () => window.removeEventListener("click", onClick, true);
}

/** Gives the focus back after a bar closed: the opener button once the bar is gone, else the canvas. */
export function returnBarFocus(canvas: HTMLElement | null): void {
  const name = opener;
  opener = null;
  if (name === null) {
    canvas?.focus();
    return;
  }
  // The tool's bar is back on the next frame.
  window.requestAnimationFrame(() => {
    const button = Array.from(document.querySelectorAll<HTMLElement>("button[aria-label]")).find((b) => b.getAttribute("aria-label") === name && !b.hasAttribute("disabled"));
    (button ?? canvas)?.focus();
  });
}
