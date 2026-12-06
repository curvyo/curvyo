// The input sink of text edit mode (ADR 0020 §5; `specs/0074-text-objects` criterion 3): one
// transparent 1 x 1 px textarea at the caret, so the IME's candidate window opens there. It holds
// focus while edit mode lasts and mirrors the string and selection for screen readers and IMEs;
// the canvas draws everything the maker sees.
import { useEffect, useLayoutEffect } from "react";

import type { TextApi } from "@/hooks/useText";

interface TextSinkProps {
  text: TextApi;
  /** The Text tool is active: the sink is mounted, so a press that starts edit mode can focus it
   * at once. Outside edit mode it takes no Tab stop. */
  mounted: boolean;
}

export function TextSink({ text, mounted }: TextSinkProps) {
  const { sinkRef, mirrorSink, bar, editing } = text;

  // The value is written by `mirrorSink` only (after every message of the sink and every sync),
  // never as `defaultValue`: React writes that prop again on every render, and WebKitGTK (the
  // Linux desktop build) then puts the caret back at 0, so Backspace found nothing to delete.
  // `editing` and `mounted`: a sink mounted after the value arrived takes it too.
  useLayoutEffect(() => {
    mirrorSink();
  }, [mirrorSink, editing, mounted]);

  const { onBeforeInput, ...handlers } = text.sinkHandlers;
  useEffect(() => {
    const sink = sinkRef.current;
    if (!sink) {
      return undefined;
    }
    sink.addEventListener("beforeinput", onBeforeInput);
    return () => sink.removeEventListener("beforeinput", onBeforeInput);
  }, [sinkRef, onBeforeInput, editing]);

  if (!editing && !mounted) {
    return null;
  }
  const size = bar.sizeMm === null ? "" : `, ${Math.round(bar.sizeMm * 100) / 100} mm`;
  return (
    <textarea
      ref={sinkRef}
      aria-label="Text"
      aria-description={`${bar.font}${size}`}
      autoCapitalize="off"
      autoComplete="off"
      autoCorrect="off"
      spellCheck={false}
      tabIndex={editing ? 0 : -1}
      {...handlers}
      className="pointer-events-none absolute m-0 resize-none overflow-hidden border-0 p-0 opacity-0 outline-none"
      style={{ left: 0, top: 0, width: 1, height: 1 }}
    />
  );
}
