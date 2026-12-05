import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { IdleCommit, TYPING_IDLE_MS, draftToWrite } from "@/lib/draftIdle";

/**
 * The local draft of a text field (`specs/0170-qr-studio` review of #574). Typing changes only the
 * draft: nothing is generated per key. The draft is written on blur or Enter (`finish`) and once the
 * maker pauses for `TYPING_IDLE_MS`; each write is one undo step. The stored text follows the document
 * (undo, selection) while the field is not being typed in. The draft is never compared with a stored
 * value that follows it, so an invalid form keeps what was typed.
 */
export function useDraftField(stored: string, write: (text: string) => void, idleMs = TYPING_IDLE_MS) {
  const [draft, setDraft] = useState(stored);
  const editing = useRef(false);
  const latest = useRef({ draft: stored, stored, write });
  const [idle] = useState(() => new IdleCommit(undefined, idleMs));
  // The handlers read the newest props through the ref, set after each commit of a render.
  useLayoutEffect(() => {
    latest.current.stored = stored;
    latest.current.write = write;
  });
  useEffect(() => {
    if (!editing.current) {
      latest.current.draft = stored;
      setDraft(stored);
    }
  }, [stored]);
  useEffect(() => () => idle.cancel(), [idle]);
  /** Writes the draft when it differs from what is stored; the answer of the field is the session's. */
  const flush = useCallback(() => {
    idle.cancel();
    const text = draftToWrite(latest.current.draft, latest.current.stored);
    if (text !== null) {
      // What is written is stored from now on, so a blur right after an idle write writes nothing twice.
      latest.current.stored = text;
      latest.current.write(text);
    }
  }, [idle]);
  /** A keystroke: the draft changes, the write is scheduled after a pause. */
  const type = useCallback(
    (text: string) => {
      editing.current = true;
      latest.current.draft = text;
      setDraft(text);
      idle.schedule(flush);
    },
    [flush, idle],
  );
  /** The field is left or Enter was pressed: the draft is written now. */
  const finish = useCallback(() => {
    editing.current = false;
    flush();
  }, [flush]);
  /** Escape: the pending write is dropped and the draft goes back to the stored text. */
  const revert = useCallback(() => {
    idle.cancel();
    editing.current = false;
    latest.current.draft = latest.current.stored;
    setDraft(latest.current.stored);
  }, [idle]);
  return { draft, type, finish, revert };
}
