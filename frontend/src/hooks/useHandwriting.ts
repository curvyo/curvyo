// The Handwriting mode of one window (`specs/0158-pen-display` slice 6; UX notes 15): the mode and
// its Pause into the session, the reading jobs off the main thread, the notices, and whether ink
// waits for Convert.
import { useCallback, useEffect, useState, useSyncExternalStore } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import { READING_ANNOUNCEMENT, handwriting, setHandwriting, subscribeHandwriting } from "@/lib/handwriting";
import { createHandwritingJobs } from "@/lib/handwritingJobs";

/** The notice durations of criteria 14 and 15, ms. */
const UNREADABLE_MS = 5000;
const FAILED_MS = 8000;

export interface HandwritingControls {
  /** The mode is on in this window. */
  on: boolean;
  /** The Pause in seconds. */
  pause: number;
  /** Ink waits: Convert is enabled. */
  hasInk: boolean;
  /** A job runs: the busy cue shows. */
  busy: boolean;
  /** The polite announcement of a long job (main window), `""` when none. */
  announcement: string;
  setOn: (on: boolean) => void;
  setPause: (seconds: number) => void;
  convert: () => void;
}

/** `edits`: a conversion starts text edit mode on its text (the main window, criterion 11). */
export function useHandwriting(editor: EditorSession, edits: boolean): HandwritingControls {
  const { getSession, addFrameHook, sync, showHistoryNotice } = editor;
  const values = useSyncExternalStore(subscribeHandwriting, handwriting);
  const [jobs] = useState(createHandwritingJobs);
  const [hasInk, setHasInk] = useState(false);
  const [busy, setBusy] = useState(false);
  const [announcement, setAnnouncement] = useState("");

  useEffect(
    () =>
      addFrameHook((session) => {
        jobs.frame(
          session,
          () => sync(),
          () => setAnnouncement(edits ? READING_ANNOUNCEMENT : ""),
        );
        setHasInk(session.handwriting_has_ink());
        setBusy(session.handwriting_busy());
        const notice = session.take_handwriting_notice();
        if (notice) {
          const { text, assertive } = JSON.parse(notice) as { text: string; assertive: boolean };
          showHistoryNotice(text, assertive ? FAILED_MS : UNREADABLE_MS, "canvas", assertive ? "alert" : "status");
        }
      }),
    [addFrameHook, jobs, sync, showHistoryNotice, edits],
  );

  // The reader's worker and weights start when the mode is on, also when it was on at load
  // (ADR 0095 W4).
  useEffect(() => {
    if (values.on) jobs.prewarm();
  }, [values.on, jobs]);

  const setOn = useCallback(
    (on: boolean) => {
      setHandwriting({ ...handwriting(), on });
      const session = getSession();
      session?.set_pencil_write(on);
      session?.set_handwriting_edits(edits);
      sync();
    },
    [getSession, sync, edits],
  );
  const setPause = useCallback((seconds: number) => setHandwriting({ ...handwriting(), pause: seconds }), []);
  const convert = useCallback(() => {
    getSession()?.handwriting_convert();
    sync();
  }, [getSession, sync]);

  return { on: values.on, pause: values.pause, hasInk, busy, announcement, setOn, setPause, convert };
}
