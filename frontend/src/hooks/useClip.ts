import { useCallback, useEffect, useRef, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import {
  CLIP_REFUSAL_MS,
  type ClipAvailabilityState,
  NO_CLIP,
  noteSelectionHoldsClip,
} from "@/lib/clipText";

/** What the Clip group of the Select bar shows and does (`specs/0067-clipping` slice 1). */
export interface ClipApi {
  availability: ClipAvailabilityState;
  /** Whether the document holds a clip group (the Export SVG… tooltip line, UX notes 5.1). */
  documentHasClips: boolean;
  /** Per entered level, outermost first: a clip group (the crumb word, UX notes 3.2). */
  clipLevels: readonly boolean[];
  /** The refusal shown under the Set clip button, or null. */
  notice: string | null;
  /** Runs Set clip or Release clip. `fromKey` posts a refusal in the canvas notice slot. */
  apply: (command: "set" | "release", fromKey?: boolean) => void;
  /** Re-reads the session. */
  refresh: () => void;
}

type ShowNotice = (
  text: string,
  ms?: number,
  source?: "canvas" | "panel",
  kind?: "status" | "alert",
) => void;

/**
 * Clip groups in the frontend: availability, the two commands and their refusals. Every decision
 * is the session's; a refusal of a press shows 4 px under the Set clip button, of the key in the
 * canvas notice slot (UX notes 2.4).
 */
export function useClip(
  getSession: () => WasmSession | null,
  onChange: () => void,
  showNotice: ShowNotice,
): ClipApi {
  const [availability, setAvailability] = useState<ClipAvailabilityState>(NO_CLIP);
  const [documentHasClips, setDocumentHasClips] = useState(false);
  const [clipLevels, setClipLevels] = useState<readonly boolean[]>([]);
  const [notice, setNotice] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null);
  const onChangeRef = useRef(onChange);
  useEffect(() => {
    onChangeRef.current = onChange;
  }, [onChange]);
  useEffect(
    () => () => {
      if (timer.current) {
        clearTimeout(timer.current);
      }
    },
    [],
  );

  const refresh = useCallback(() => {
    const session = getSession();
    if (!session) {
      return;
    }
    const raw = session.clip_availability();
    const next: ClipAvailabilityState = {
      setClip: raw.set_clip,
      releaseClip: raw.release_clip,
      note: raw.note,
      holdsClipGroup: raw.holds_clip_group,
    };
    raw.free();
    noteSelectionHoldsClip(next.holdsClipGroup);
    setAvailability((previous) =>
      previous.setClip === next.setClip &&
      previous.releaseClip === next.releaseClip &&
      previous.note === next.note &&
      previous.holdsClipGroup === next.holdsClipGroup
        ? previous
        : next,
    );
    setDocumentHasClips(session.document_has_clip_groups());
    const levels = session.context_clip_levels();
    setClipLevels((previous) =>
      previous.length === levels.length && previous.every((c, i) => c === (levels[i] === "1"))
        ? previous
        : [...levels].map((c) => c === "1"),
    );
  }, [getSession]);

  const apply = useCallback(
    (command: "set" | "release", fromKey = false) => {
      const session = getSession();
      if (!session) {
        return;
      }
      const raw = command === "set" ? session.set_clip_selection() : session.release_clip_selection();
      const result = { kind: raw.kind, notice: raw.notice };
      raw.free();
      // Only a refusal is a notice (customer rule of 2026-10-31).
      if (result.kind === "refused" && result.notice !== "") {
        if (fromKey) {
          showNotice(result.notice, CLIP_REFUSAL_MS, "canvas", "alert");
        } else {
          setNotice(result.notice);
          if (timer.current) {
            clearTimeout(timer.current);
          }
          timer.current = setTimeout(() => setNotice(null), CLIP_REFUSAL_MS);
        }
      } else {
        setNotice(null);
      }
      onChangeRef.current();
    },
    [getSession, showNotice],
  );

  return { availability, documentHasClips, clipLevels, notice, apply, refresh };
}
