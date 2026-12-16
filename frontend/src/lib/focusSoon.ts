// Moving the focus to a control that appears with the next render (an in-place form closed and
// its opener is back): `docs/ui-elements.md` §17, focus back on the control that opened the form.

/** Focuses the first element matching `selector` once the next render is on screen. */
export function focusSoon(selector: string): void {
  window.requestAnimationFrame(() => {
    document.querySelector<HTMLElement>(selector)?.focus();
  });
}
