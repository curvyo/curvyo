// What the Encoded content shows of a secret (`specs/0170-qr-studio` criterion 15, UX notes 3.4): the
// payload with the password hidden while Show is off, the real text with Show on or while the maker
// edits it raw. Copy always takes the real payload. The masked text is the core's (it knows where the
// password sits); the shell only chooses.

/** The text the Encoded content block shows. */
export function shownPayload(payload: string, masked: string | null, show: boolean): string {
  return masked !== null && !show ? masked : payload;
}

/** The name and tooltip of the Show button of a password field. */
export function showName(shown: boolean): string {
  return shown ? "Hide password" : "Show password";
}
