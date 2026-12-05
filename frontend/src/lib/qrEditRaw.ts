// The state of the Edit raw switch (`specs/0170-qr-studio` criterion 7, Frage 503 A): the draft is
// view state, dropped when the switch goes off or Escape is pressed, committed with Ctrl+Enter or
// when focus leaves. What a commit means (the type reads it back, or the code becomes Raw text) is
// Rust's; the shell only sends the text.

/** The switch and the uncommitted text. */
export interface EditRaw {
  on: boolean;
  draft: string;
}

/** Edit raw is off; its draft is the stored payload. */
export function off(stored: string): EditRaw {
  return { on: false, draft: stored };
}

/** Turning Edit raw on writes nothing: the draft starts as the stored payload. */
export function turnOn(stored: string): EditRaw {
  return { on: true, draft: stored };
}

/** Turning Edit raw off drops an uncommitted draft, as Escape does, and restores the form. */
export function turnOff(stored: string): EditRaw {
  return off(stored);
}

/** Escape: the draft goes back to the stored payload and the switch stays on. */
export function escape(state: EditRaw, stored: string): EditRaw {
  return { on: state.on, draft: stored };
}

/** Typing changes only the draft. */
export function type(state: EditRaw, text: string): EditRaw {
  return { on: state.on, draft: text };
}

/** The text to commit, `null` when the draft is the stored payload (nothing to write). */
export function commitText(state: EditRaw, stored: string): string | null {
  return state.on && state.draft !== stored ? state.draft : null;
}

/** The stored payload followed the document (undo, selection) while no draft is being typed. */
export function follow(state: EditRaw, stored: string, typing: boolean): EditRaw {
  return typing ? state : { on: state.on, draft: stored };
}
