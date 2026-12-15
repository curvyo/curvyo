// Where the focus goes when the "Change address..." form closes (`specs/yccg-cloud/ux-notes.md`
// 3.3): back to the button that opened it after Escape or Cancel; after a change that went
// through, the notice is gone, so it goes to the own row's details button, else Add device (the
// rule after a Remove).

/** `was` and `now`: whether the form was and is open; `stillPlain`: a notice is still shown. */
export function focusAfterForm(was: boolean, now: boolean, stillPlain: boolean): "change-button" | "own-row" | "" {
  if (!was || now) {
    return "";
  }
  return stillPlain ? "change-button" : "own-row";
}

/** The focus after OK on the "deleted" alert of My devices (b2b UX review M5): the alert and its
 * button are gone, so it goes to Add device, the next step in "Only this device".
 * `was` and `now`: whether the alert showed before and shows now. */
export function focusAfterDeletedAlert(was: boolean, now: boolean): "add" | "" {
  return was && !now ? "add" : "";
}
