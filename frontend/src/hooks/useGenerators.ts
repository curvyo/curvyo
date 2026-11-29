import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import {
  type GeneratedView,
  type GeneratorKindEntry,
  decodeGeneratedView,
  canvasNoticeLook,
  decodeKinds,
} from "@/lib/generatedView";

type GeneratorsEditor = Pick<EditorSession, "getSession" | "sync" | "syncRevision" | "showHistoryNotice">;

/** How long a clamp notice stays (UX notes §6). */
const NOTICE_MS = 3000;

/** The Generators bar: the kinds and the chosen one (`specs/0141` UX notes §1). */
export interface GeneratorKindsApi {
  kinds: GeneratorKindEntry[];
  /** `<extension>/<kind>` of the armed segment, empty while none is armed (`specs/0151` slice 1). */
  kind: string;
  /** A press on a segment: arms it, or releases it when it is the armed one. */
  toggleKind: (kind: string) => void;
}

/** The Generators bar's state. */
export function useGeneratorKinds(editor: GeneratorsEditor): GeneratorKindsApi {
  const { getSession, sync, syncRevision } = editor;
  const kinds = useMemo(() => {
    void syncRevision;
    const session = getSession();
    return session ? decodeKinds(session.generator_kinds_json()) : [];
  }, [getSession, syncRevision]);
  const kind = useMemo(() => {
    void syncRevision;
    return getSession()?.generator_kind() ?? "";
  }, [getSession, syncRevision]);
  const toggleKind = useCallback(
    (next: string) => {
      getSession()?.toggle_generator_kind(next);
      sync();
    },
    [getSession, sync],
  );
  return { kinds, kind, toggleKind };
}

/** The Generator block of the Style tab (`specs/0141` UX notes §3, §6, §11, §12). */
export interface GeneratorBlockApi {
  /** The one selected generated object's rows, `null` for no block. */
  view: GeneratedView | null;
  /** The clamp notice of the last edit and the key of the edited row it sits under, an overlay
   * for three seconds. */
  notice: { key: string; text: string } | null;
  /** A number, switch or choice into a row; `"committed"`, `"unchanged"` or `"invalid:<code>"`. */
  setValue: (key: string, value: number | boolean | string | [number, number, number]) => string;
  /** A value stepped or typed into a row, drawn on the canvas without writing (UX notes §7). */
  preview: (key: string, value: number | string | [number, number, number]) => void;
  /** The eyedropper of the colour row `index` (`colourIndex`): starts, or ends when running. */
  beginColourPick: (index: number) => void;
  /** The hue, saturation and value of a packed colour, and the packed colour of those (Rust's rounding). */
  hsvOf: (rgb: number) => [number, number, number];
  rgbOf: (hue: number, saturation: number, value: number) => number;
  /** Drops the preview of a stepped value (Escape, or the field left without a commit). */
  cancelPreview: () => void;
  /** The Symbology group's press: switches the selected code to this kind in one step. */
  switchKind: (kind: string) => void;
  /** Convert to paths. */
  convert: () => void;
  /** Replace outline: arms the pick of a new outline (`0149`). */
  replaceOutline: () => void;
  /** Detach part: the part gets operations of its own (`0147` criterion 15); one step. */
  detachPart: (key: string) => void;
  /** Attach part: the part runs with the box's operations again; one step. */
  attachPart: (key: string) => void;
}

/** The Generator block's state; also shows the once-only notice of an opened file with a
 * generator this version does not have, in the canvas notice slot. */
export function useGeneratorBlock(editor: GeneratorsEditor): GeneratorBlockApi {
  const { getSession, sync, syncRevision, showHistoryNotice } = editor;
  const view = useMemo(() => {
    void syncRevision;
    const session = getSession();
    return session ? decodeGeneratedView(session.generated_panel_json()) : null;
  }, [getSession, syncRevision]);
  const [notice, setNotice] = useState<{ key: string; text: string } | null>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  useEffect(() => {
    void syncRevision;
    const text = getSession()?.take_generated_notice() ?? "";
    if (text !== "") {
      const look = canvasNoticeLook(text);
      showHistoryNotice(text, look.ms, "canvas", look.kind);
    }
  }, [getSession, syncRevision, showHistoryNotice]);

  const setValue = useCallback(
    (key: string, value: number | boolean | string | [number, number, number]): string => {
      const session = getSession();
      if (!session) {
        return "invalid:number";
      }
      const answer = JSON.parse(session.set_generated_value(key, JSON.stringify(value))) as {
        written?: boolean;
        notices?: string[];
        error?: string;
      };
      sync();
      if (answer.error !== undefined) {
        return "invalid:number";
      }
      window.clearTimeout(timer.current);
      const text = (answer.notices ?? []).join(" ");
      setNotice(text === "" ? null : { key, text });
      if (text !== "") {
        timer.current = window.setTimeout(() => setNotice(null), NOTICE_MS);
      }
      return answer.written ? "committed" : "unchanged";
    },
    [getSession, sync],
  );
  const preview = useCallback(
    (key: string, value: number | string | [number, number, number]) => {
      const session = getSession();
      if (!session) {
        return;
      }
      session.preview_generated_value(key, JSON.stringify(value));
      sync();
    },
    [getSession, sync],
  );
  const cancelPreview = useCallback(() => {
    getSession()?.cancel_generated_preview();
    sync();
  }, [getSession, sync]);
  const switchKind = useCallback(
    (kind: string) => {
      getSession()?.switch_generated_kind(kind);
      setNotice(null);
      sync();
    },
    [getSession, sync],
  );
  const convert = useCallback(() => {
    getSession()?.convert_selected_generated();
    setNotice(null);
    sync();
  }, [getSession, sync]);
  const replaceOutline = useCallback(() => {
    getSession()?.begin_replace_outline();
    sync();
  }, [getSession, sync]);
  const detachPart = useCallback(
    (key: string) => {
      getSession()?.detach_generated_part(key);
      sync();
    },
    [getSession, sync],
  );
  const attachPart = useCallback(
    (key: string) => {
      getSession()?.attach_generated_part(key);
      sync();
    },
    [getSession, sync],
  );
  const beginColourPick = useCallback(
    (index: number) => {
      getSession()?.begin_colour_pick(`generated-${index}`);
      sync();
    },
    [getSession, sync],
  );
  const hsvOf = useCallback(
    (rgb: number): [number, number, number] => {
      const [hue, saturation, value] = getSession()?.colour_hsv(rgb) ?? [-1, 0, 0];
      return [hue, saturation, value];
    },
    [getSession],
  );
  const rgbOf = useCallback(
    (hue: number, saturation: number, value: number) => getSession()?.hsv_colour(hue, saturation, value) ?? 0,
    [getSession],
  );
  return {
    view,
    notice,
    setValue,
    preview,
    beginColourPick,
    hsvOf,
    rgbOf,
    cancelPreview,
    switchKind,
    convert,
    replaceOutline,
    detachPart,
    attachPart,
  };
}

/** The Select bar's Box from path (`specs/0149-path-box` UX notes §1.1). */
export interface BoxFromPathApi {
  /** One closed outline is selected: the button is in the bar. */
  shown: boolean;
  /** The press: builds the box, or shows the refusal under the button. */
  apply: () => void;
  /** The refusal under the button, `null` once it ended. */
  notice: { id: number; text: string } | null;
}

/** How long a refusal stays (row "Action notice": 8 s). */
const REFUSAL_MS = 8000;

/** The Box from path button's state; every decision is the session's. */
export function useBoxFromPath(editor: GeneratorsEditor): BoxFromPathApi {
  const { getSession, sync, syncRevision } = editor;
  const shown = useMemo(() => {
    void syncRevision;
    return getSession()?.box_from_path_shown() ?? false;
  }, [getSession, syncRevision]);
  const [notice, setNotice] = useState<{ id: number; text: string } | null>(null);
  const counter = useRef(0);
  useEffect(() => {
    if (!notice) {
      return undefined;
    }
    const timer = window.setTimeout(() => setNotice(null), REFUSAL_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);
  const apply = useCallback(() => {
    const session = getSession();
    const text = session?.apply_box_from_path() ?? "";
    if (text !== "") {
      // The session also keeps the refusal for the canvas notice slot; here it shows under the
      // button only (UX notes §1.1), so it is taken before the sync shows it a second time.
      session?.take_generated_notice();
    }
    sync();
    counter.current += 1;
    setNotice(text === "" ? null : { id: counter.current, text });
  }, [getSession, sync]);
  return { shown, apply, notice };
}
