import { type PageRowDragApi, usePageRowDrag } from "@/hooks/usePageRowDrag";
import { useCallback, useMemo, useState } from "react";

import { readPages, type PageRow } from "@/lib/pages";
import type { WasmSession } from "@/lib/editorSession";

/** What the Properties panel's body shows (`curvyo-ui-core::panel_content`). */
export type PanelContent =
  | "snapping"
  | "grid"
  | "sketches"
  | "parameters"
  | "share"
  | "workbench"
  | "operations"
  | "materials"
  | "fixtures"
  | "tools"
  | "fabrics"
  | "machines"
  | "file" | "document" | "style" | "layers" | "history" | "fonts" | "library" | "empty";

/** One tab of the panel's strip (`curvyo-ui-core::panel_tabs`). */
export interface PanelTabView {
  /** Sent back on a press: "file", "document", "style", "layers" or "history". */
  name: string;
  /** The accessible name. */
  label: string;
  tooltip: string;
  /** False for the dimmed Style tab with nothing in scope. */
  enabled: boolean;
}

/** The unit symbols the document stores (`DisplayUnit`). */
export type UnitSymbol = "mm" | "cm" | "in";

/** What Fit to content did. */
export type FitResult =
  | { kind: "fitted" }
  | { kind: "already-fits" }
  | { kind: "empty" }
  | { kind: "blocked" }
  | { kind: "too-large"; message: string };

/** One preset button (`curvyo-ui-core::document_presets_view`). */
export interface PresetButton {
  /** The index of its group in `groupNames`. */
  group: number;
  id: string;
  name: string;
  /** "Paper A4". */
  accessible: string;
  /** The tooltip: lines separated by a newline. */
  tooltip: string;
  pressed: boolean;
}

/** What the presets part of the Document section shows. */
export interface PresetsView {
  /** "A4, portrait", "Custom". */
  subject: string;
  orientation: "portrait" | "landscape" | "none";
  groupNames: string[];
  presets: PresetButton[];
}

/** A plain-JS copy of what the session says about the document: the panel's
 * content, the size fields, the unit and the status bar's size text. Every
 * text is formatted in Rust. */
export interface DocumentView {
  pages: PageRow[];
  content: PanelContent;
  /** The active tab's name. */
  activeTab: string;
  tabs: PanelTabView[];
  unit: UnitSymbol;
  widthText: string;
  heightText: string;
  /** The message of a refused size, the limits in the display unit. */
  sideMessage: string;
  hasObjects: boolean;
  /** The status bar's size readout, e.g. "210.0 × 297.0 mm". */
  sizeText: string;
  presets: PresetsView;
  /** What the last size change, drop or delete did to the other pages, for screen readers only:
   * "2 pages moved.", empty when none moved (`specs/0109` ux-notes §7). */
  movedText: string;
}

/** Before a session exists: nothing is shown, no text is formatted here (the
 * formats live in Rust). */
const INITIAL: DocumentView = {
  pages: [],
  content: "document",
  activeTab: "document",
  tabs: [],
  unit: "mm",
  widthText: "",
  heightText: "",
  sideMessage: "",
  hasObjects: false,
  sizeText: "",
  presets: { subject: "", orientation: "none", groupNames: [], presets: [] },
  movedText: "",
};

function readPresets(session: WasmSession): PresetsView {
  const raw = session.document_presets_view();
  const groups = raw.preset_group;
  const ids = raw.preset_ids;
  const names = raw.preset_names;
  const accessible = raw.preset_accessible;
  const tooltips = raw.preset_tooltips;
  const pressed = raw.preset_pressed;
  const view: PresetsView = {
    subject: raw.subject,
    orientation: raw.orientation as PresetsView["orientation"],
    groupNames: raw.group_names,
    presets: Array.from(ids, (id, index) => ({
      group: groups[index],
      id,
      name: names[index],
      accessible: accessible[index],
      tooltip: tooltips[index],
      pressed: pressed[index] === 1,
    })),
  };
  raw.free();
  return view;
}

function readPanel(
  session: WasmSession,
): Pick<DocumentView, "content" | "activeTab" | "tabs"> {
  const raw = session.panel_view();
  const enabled = raw.tab_enabled;
  const labels = raw.tab_labels;
  const tooltips = raw.tab_tooltips;
  const panel = {
    content: raw.content as PanelContent,
    activeTab: raw.active,
    tabs: Array.from(raw.tab_names, (name, index) => ({
      name,
      label: labels[index],
      tooltip: tooltips[index],
      enabled: enabled[index] === 1,
    })),
  };
  raw.free();
  return panel;
}

function readView(session: WasmSession | null): DocumentView {
  if (!session) {
    return INITIAL;
  }
  return {
    ...readPanel(session),
    unit: session.display_unit() as UnitSymbol,
    pages: readPages(session.pages_json()),
    widthText: session.document_side_text("width"),
    heightText: session.document_side_text("height"),
    sideMessage: session.document_side_message(),
    hasObjects: session.document_has_objects(),
    sizeText: session.size_text(),
    presets: readPresets(session),
    movedText: session.pages_moved_text(),
  };
}

export interface DocumentPanelApi {
  pageAction: (
    action:
      | "add"
      | "activate"
      | "delete"
      | "rename"
      | "reorder"
      | "frameOnly"
      | "move",
    id?: string,
    value?: string | number | boolean,
    y?: number,
  ) => void;
  view: DocumentView;
  /** The drag of a page row onto the canvas (`specs/0099` criteria 8 to 10). */
  rowDrag: PageRowDragApi;
  /** The status bar's cursor readout for a document point in millimetres. */
  cursorText: (xMm: number, yMm: number) => string;
  /** Enter, Tab or leaving a size field: `"committed"`, `"unchanged"` or
   * `"invalid:number"`. */
  setSide: (side: "width" | "height", text: string) => string;
  setUnit: (unit: UnitSymbol) => void;
  /** A press on a preset button; Rust decides whether anything is written. */
  pickPreset: (id: string) => void;
  /** A press on an orientation item. */
  setOrientation: (orientation: "portrait" | "landscape") => void;
  fit: () => FitResult;
  /** Re-reads the view after a command that did not go through this hook. */
  refresh: () => void;
  /** A press on a tab of the strip (also an arrow key on it). `false` when the session refused it
   * (the dimmed Style tab). */
  pressTab: (name: string) => boolean;
  /** Shift+Ctrl+F or Shift+Ctrl+D: the tab the shortcut names. */
  shortcut: (
    tab: "style" | "document" | "history" | "layers" | "fonts",
  ) => void;
}

interface EditorHandle {
  /** Publishes page-owned workbench state after page commands. */
  sync: () => void;
  getSession: () => WasmSession | null;
  syncRevision: number;
  /** Re-reads the cursor readout after a command moved the document. */
  refreshCursor: () => void;
  /** The canvas: the row drag's coordinates, and focus after a drop (`specs/0099` criterion 8). */
  containerRef: React.RefObject<HTMLDivElement | null>;
  /** The canvas notice slot (the fit notice of a page placed into a slot, `specs/0154`). */
  showHistoryNotice: (text: string, ms?: number, source?: "canvas" | "panel", kind?: "status" | "alert") => void;
}

/**
 * The document's panel state and commands (`specs/0015-document-size-and-
 * rulers/`, criteria 12, 14 to 27a, 33 to 36). The snapshot is re-read
 * whenever the session says its UI state changed (`syncRevision`: a New, an
 * Open, a selection, a pen click) or a command here changed something. Every
 * rule is the session's; this forwards each control's command.
 */
export function useDocumentPanel(editor: EditorHandle): DocumentPanelApi {
  const { getSession, syncRevision, refreshCursor } = editor;
  const [local, setLocal] = useState(0);
  const refresh = useCallback(() => setLocal((n) => n + 1), []);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const read = useMemo(
    () => readView(getSession()),
    [getSession, syncRevision, local],
  );
  // While a document is being exchanged there is no session: the File tab stays as it was, so its
  // lists are not taken from the page (`specs/yccg-cloud` c1 fix round 12, N31).
  const [shown, setShown] = useState(read);
  const view = read === INITIAL && shown.activeTab === "file" ? shown : read;
  if (view !== shown) {
    setShown(view);
  }

  const setSide = useCallback(
    (side: "width" | "height", text: string): string => {
      const session = getSession();
      if (!session) {
        return "unchanged";
      }
      const outcome = session.set_document_side(side, text);
      refresh();
      if (outcome === "committed") {
        refreshCursor();
      }
      return outcome;
    },
    [getSession, refresh, refreshCursor],
  );

  const setUnit = useCallback(
    (unit: UnitSymbol) => {
      getSession()?.set_display_unit(unit);
      refresh();
    },
    [getSession, refresh],
  );

  const pickPreset = useCallback(
    (id: string) => {
      const outcome = getSession()?.apply_document_preset(id);
      refresh();
      if (outcome === "committed") {
        refreshCursor();
      }
    },
    [getSession, refresh, refreshCursor],
  );

  const setOrientation = useCallback(
    (orientation: "portrait" | "landscape") => {
      const outcome = getSession()?.set_document_orientation(orientation);
      refresh();
      if (outcome === "committed") {
        refreshCursor();
      }
    },
    [getSession, refresh, refreshCursor],
  );

  const fit = useCallback((): FitResult => {
    const session = getSession();
    if (!session) {
      return { kind: "empty" };
    }
    const outcome = session.fit_document();
    refresh();
    if (outcome === "fitted") {
      refreshCursor();
    }
    if (outcome.startsWith("too-large:")) {
      return { kind: "too-large", message: outcome.slice("too-large:".length) };
    }
    return { kind: outcome as "fitted" | "already-fits" | "empty" | "blocked" };
  }, [getSession, refresh, refreshCursor]);

  const pressTab = useCallback(
    (name: string): boolean => {
      const accepted = getSession()?.press_panel_tab(name) ?? false;
      refresh();
      return accepted;
    },
    [getSession, refresh],
  );

  const shortcut = useCallback(
    (tab: "style" | "document" | "history" | "layers" | "fonts") => {
      const session = getSession();
      if (tab === "style") {
        session?.panel_shortcut_style();
      } else if (tab === "history") {
        session?.panel_shortcut_history();
      } else if (tab === "layers") {
        session?.panel_shortcut_layers();
      } else if (tab === "fonts") {
        session?.panel_shortcut_fonts();
      } else {
        session?.panel_shortcut_document();
      }
      refresh();
    },
    [getSession, refresh],
  );

  const cursorText = useCallback(
    (xMm: number, yMm: number) => getSession()?.cursor_text(xMm, yMm) ?? "",
    [getSession],
  );

  const rowDrag = usePageRowDrag(
    getSession,
    () => editor.containerRef.current,
    () => {
      editor.sync();
      refresh();
      editor.containerRef.current?.focus({ preventScroll: true });
    },
    (text, kind) => editor.showHistoryNotice(text, kind === "alert" ? 8000 : 3000, "canvas", kind),
  );
  const pageAction: DocumentPanelApi["pageAction"] = (
    action,
    id = "",
    value = "",
    y = 0,
  ) => {
    const session = getSession();
    if (!session) return;
    switch (action) {
      case "add":
        session.add_page();
        break;
      case "activate":
        session.activate_page(id);
        break;
      case "delete":
        session.delete_page(id);
        break;
      case "rename":
        session.rename_page(id, String(value));
        break;
      case "reorder":
        session.reorder_page(id, Number(value));
        break;
      case "frameOnly":
        session.set_page_frame_only(id, Boolean(value));
        break;
      case "move":
        session.move_page_to(id, Number(value), y);
        break;
    }
    editor.sync();
    refresh();
    refreshCursor();
  };

  return {
    pageAction,
    rowDrag,
    view,
    cursorText,
    setSide,
    setUnit,
    pickPreset,
    setOrientation,
    fit,
    refresh,
    pressTab,
    shortcut,
  };
}
