import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import { type GestureEnds, usePreviewGesture } from "@/hooks/usePreviewGesture";
import { type ScanRunner, createScanRunner } from "@/lib/scanJobs";
import type { ScanConditions } from "@/lib/qrChecks";
import {
  type GeneratedEntry,
  type GeneratedView,
  type GeneratorKindEntry,
  decodeGeneratedView,
  canvasNoticeLook,
  decodeKinds,
  decodeCoordinates,
} from "@/lib/generatedView";

type GeneratorsEditor = Pick<EditorSession, "getSession" | "sync" | "syncRevision" | "showHistoryNotice">;

/** How long a clamp notice stays (UX notes §6). */
const NOTICE_MS = 3000;

/** A colour row's drag: the release writes the value the session previews, Escape drops it. */
const GENERATED_ENDS: GestureEnds = {
  commit: (session) => session.commit_generated_preview(),
  cancel: (session) => session.cancel_generated_preview(),
};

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

/** The decoder test of a QR code's Checks group (`specs/0170` slice 4). */
export interface ScanApi {
  /** A test runs in the worker (the button shows its Busy look). */
  busy: boolean;
  /** Run decoder test: a newer press, or a change of the code, replaces a running test. */
  run: () => void;
  /** The conditions the next test runs under (session state, never stored); 0 is off. */
  setConditions: (conditions: ScanConditions) => void;
}

/** The Data and Layout groups of a QR series (`specs/0170` slice 5, UX notes section 16). */
export interface SeriesApi {
  /** A table is loading or reloading: the Data group is inert and says so (criterion 70). */
  busy: boolean;
  /** One setting of the series (`source`, `counter_start`, `columns`, `label_text`, ...), one step;
   * the answer is `""` or the sentence of the refusal ("Unlink the clones of this code first"). */
  setValue: (field: string, value: unknown) => string;
  /** A table read from a picked file, or the file read before (`reload`); `""` or the sentence of a fault. */
  loadTable: (file: File | null, reload: boolean) => Promise<string>;
  /** Whether a file was picked in this session, so Reload can read it again without asking. */
  hasFile: boolean;
  /** The row the Batch preview's stepper shows. */
  setRow: (row: number) => void;
}

/** The Generator block of the Style tab (`specs/0141` UX notes §3, §6, §11, §12). */
export interface GeneratorBlockApi {
  /** The Data and Layout groups of a QR series. */
  series: SeriesApi;
  /** The Checks group's decoder test. */
  scan: ScanApi;
  /** The one selected generated object's rows, `null` for no block. */
  view: GeneratedView | null;
  /** The clamp notice of the last edit and the key of the edited row it sits under, an overlay
   * for three seconds. */
  notice: { key: string; text: string } | null;
  /** A number, switch or choice into a row; `"committed"`, `"unchanged"` or `"invalid:<code>"`. */
  setValue: (key: string, value: number | boolean | string | [number, number, number] | GeneratedEntry[]) => string;
  /** Several values in one step; the first key is the field the maker edited and names the step
   * (`0170` Q8). Returns like `setValue`. */
  setValues: (pairs: [string, unknown][]) => string;
  /** A value stepped or typed into a row, drawn on the canvas without writing (UX notes §7). */
  preview: (key: string, value: number | string | [number, number, number] | GeneratedEntry[]) => void;
  /** A tick of a colour row's picker: shown on the next frame; the gesture's release, the key-up
   * of its arrow key or a window blur writes it once, Escape drops it (`usePreviewGesture`). */
  previewColour: (key: string, rgb: [number, number, number]) => void;
  /** The release of a click on a colour row's picker: the colour it showed is written now. */
  settleColour: () => void;
  /** The eyedropper of the colour row `index` (`colourIndex`): starts, or ends when running. */
  beginColourPick: (index: number) => void;
  /** The hue, saturation and value of a packed colour, and the packed colour of those (Rust's rounding). */
  hsvOf: (rgb: number) => [number, number, number];
  rgbOf: (hue: number, saturation: number, value: number) => number;
  /** The position a pasted text holds as two decimal texts, `null` when it is no pair
   * (`0170` criterion 29): the core parses, the shell only asks. */
  parseCoordinates: (text: string) => { latitude: string; longitude: string } | null;
  /** A typed calendar date or time as the form writes it back (`2026-12-24`, `17:00`), `null` when it reads
   * as neither (`0170` criterion 36): the core parses, the shell only asks. */
  normaliseCalendar: (kind: "date" | "time", text: string) => string | null;
  /** Drops the preview of a stepped value (Escape, or the field left without a commit). */
  cancelPreview: () => void;
  /** The Symbology group's press: switches the selected code to this kind in one step. */
  switchKind: (kind: string) => void;
  /** Convert to paths of the selected generated object (not offered for a QR code, `0170`). */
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
  const runner = useRef<ScanRunner | null>(null);
  const [scanBusy, setScanBusy] = useState(false);
  const runs = useRef(0);
  useEffect(() => () => runner.current?.cancel(), []);
  const scan = useMemo<ScanApi>(
    () => ({
      busy: scanBusy,
      run: () => {
        const session = getSession();
        const request = session?.code_scan_request_json() ?? "";
        if (request === "") {
          return;
        }
        runner.current ??= createScanRunner();
        const mine = ++runs.current;
        setScanBusy(true);
        runner.current
          .run(request)
          .then((answer) => {
            if (mine === runs.current) {
              // The session keeps it only while it still describes the selected code.
              getSession()?.set_code_scan_report(answer);
              sync();
            }
          })
          .catch(() => {})
          .finally(() => {
            if (mine === runs.current) {
              setScanBusy(false);
            }
          });
      },
      setConditions: (conditions) => {
        getSession()?.set_code_scan_conditions(JSON.stringify(conditions));
        sync();
      },
    }),
    [getSession, sync, scanBusy],
  );

  const [seriesBusy, setSeriesBusy] = useState(false);
  // The file read for each code in this session (Reload reads it again, never another code's).
  const pickedFiles = useRef(new Map<string, File>());
  const subject = view?.series?.id ?? "";
  const series = useMemo<SeriesApi>(
    () => ({
      busy: seriesBusy,
      hasFile: pickedFiles.current.has(subject),
      setValue: (field, value) => {
        const session = getSession();
        if (!session) {
          return "";
        }
        const answer = JSON.parse(session.set_series_value(field, JSON.stringify(value))) as { error?: string };
        sync();
        return answer.error ?? "";
      },
      loadTable: async (file, reload) => {
        const source = file ?? pickedFiles.current.get(subject) ?? null;
        if (!source) {
          return "";
        }
        setSeriesBusy(true);
        try {
          const bytes = new Uint8Array(await source.arrayBuffer());
          // The group shows "Loading table..." before the synchronous pre-flight blocks the thread:
          // two frames, so the busy state is painted first.
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          const session = getSession();
          if (!session) {
            return "";
          }
          const answer = JSON.parse(session.load_series_table(source.name, bytes, reload)) as { error?: string };
          if (answer.error === undefined) {
            pickedFiles.current.set(subject, source);
          }
          sync();
          return answer.error ?? "";
        } catch {
          // The file cannot be read again: the picker asks.
          pickedFiles.current.delete(subject);
          return "Choose the table again.";
        } finally {
          setSeriesBusy(false);
        }
      },
      setRow: (row) => {
        getSession()?.set_series_preview_row(row);
        sync();
      },
    }),
    [getSession, sync, seriesBusy, subject],
  );

  useEffect(() => {
    void syncRevision;
    const text = getSession()?.take_generated_notice() ?? "";
    if (text !== "") {
      const look = canvasNoticeLook(text);
      showHistoryNotice(text, look.ms, "canvas", look.kind);
    }
  }, [getSession, syncRevision, showHistoryNotice]);

  const setValue = useCallback(
    (key: string, value: number | boolean | string | [number, number, number] | GeneratedEntry[]): string => {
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
  const setValues = useCallback(
    (pairs: [string, unknown][]): string => {
      const session = getSession();
      if (!session) {
        return "invalid:number";
      }
      const answer = JSON.parse(session.set_generated_values(JSON.stringify(pairs))) as {
        written?: boolean;
        error?: string;
      };
      sync();
      if (answer.error !== undefined) {
        return "invalid:number";
      }
      setNotice(null);
      return answer.written ? "committed" : "unchanged";
    },
    [getSession, sync],
  );
  const preview = useCallback(
    (key: string, value: number | string | [number, number, number] | GeneratedEntry[]) => {
      const session = getSession();
      if (!session) {
        return;
      }
      session.preview_generated_value(key, JSON.stringify(value));
      sync();
    },
    [getSession, sync],
  );
  const parseCoordinates = useCallback(
    (text: string) => {
      const answer = getSession()?.parse_pasted_coordinates(text) ?? "null";
      return decodeCoordinates(answer);
    },
    [getSession],
  );
  const normaliseCalendar = useCallback(
    (kind: "date" | "time", text: string) => {
      try {
        const answer = JSON.parse(getSession()?.normalise_calendar_text(kind, text) ?? "null") as unknown;
        return typeof answer === "string" ? answer : null;
      } catch {
        return null;
      }
    },
    [getSession],
  );
  const colourGesture = usePreviewGesture(getSession, sync, GENERATED_ENDS);
  const queueColour = colourGesture.queue;
  const previewColour = useCallback(
    (key: string, rgb: [number, number, number]) => {
      const text = JSON.stringify(rgb);
      queueColour((session) => session.preview_generated_value(key, text));
    },
    [queueColour],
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
    setNotice(null);
    getSession()?.convert_selected_generated();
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
    series,
    scan,
    view,
    notice,
    setValue,
    setValues,
    preview,
    previewColour,
    settleColour: colourGesture.settle,
    beginColourPick,
    hsvOf,
    rgbOf,
    parseCoordinates,
    normaliseCalendar,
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
