import { useCallback, useEffect, useRef, useState } from "react";

import type { DocumentPanelApi } from "@/hooks/useDocumentPanel";
import type { EditorSession, ImportOrigin, OpenFileResult } from "@/hooks/useEditorSession";
import { setImportReport } from "@/lib/importReport";
import type { PanelOpenApi } from "@/hooks/usePanelOpen";
import type { OpenBytesPayload, OpenErrorPayload, OpenPayload, SaveOutcome } from "@/lib/projectState";
import {
  baseName,
  type ReplacingKind,
  projectTitle,
  titleNameOf,
} from "@/lib/projectText";
import { isMac } from "@/lib/historyText";
import { answerBytes } from "@/lib/binaryArgs";
import { createBusyGate } from "@/lib/busyGate";
import { joinedPack } from "@/lib/joinedPack";
import { templateOutcome } from "@/lib/guideText";
import { closePenWindow, downloadSvg, invoke, isTauri, listen, PLATFORM } from "@/platform/host";
import { withGradientNotice } from "@/hooks/useGradient";
import { type JobCheck, useJobCheck } from "@/hooks/useJobCheck";
import type { LocalJobApi } from "@/hooks/useLocalJob";
import { parseViewOnly } from "@/lib/viewOnly";
import { UNSENT_POLL_MS, type UnsentKind, initialUnsent, readSessionUnsent, waitForUnsent } from "@/lib/unsentEdits";
import { isViewOnly, refuseViewOnly, setViewOnly, useViewOnly } from "@/lib/viewOnlyStore";
import { parseSvgExportAnswer, parseTimedNotice, type SvgExportOptions } from "@/lib/svgExport";
import {
  clipboard_notice,
  import_busy_notice,
  svg_busy_notice,
  svg_export_busy_notice,
  svg_export_busy_objects,
  svg_export_name,
  svg_export_nothing_selected,
  svg_export_notice,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The browser build on a Mac uses Cmd as well. */
const MAC = isMac(navigator.platform);

/** A command of the File tab: the names `curvyo-ui-core`'s chord table uses. */
export type FileCommandName = "new" | "open" | "save" | "save-as" | "close" | "quit" | "import";

/** A file for the Import button: its name and bytes. */
export interface ImportFile {
  name: string;
  bytes: Uint8Array;
  /** A local file the host did not read because it is this many bytes long, over the import's
   * file limit (`specs/0087-image-clipboard-and-drop` criterion 6). */
  tooLarge?: number;
}

/** Files dropped on the canvas and the drop point in canvas CSS pixels. */
export interface DroppedFiles {
  files: ImportFile[];
  at: { x: number; y: number };
}

/** What a replacing action will do once the maker has answered the check. */
type Action =
  | { kind: "new" }
  | { kind: "open" }
  | { kind: "close" }
  | { kind: "quit" }
  | { kind: "handover"; path: string; bytes: number[] }
  /** A workspace action (`specs/0095-workspace`): `then` runs once the check let it. */
  | { kind: "then"; ends: ReplacingKind; then: () => Promise<void> | void; subject?: string };

/** Who asked: a button of the File tab, or something outside it (a chord, the window close, the
 * operating system handing over a file). */
type Origin = { button: FileCommandName } | { refocus: () => void } | "outside";

/** The inline check of unsaved changes while it shows (`specs/0051-sidebar-and-no-menu/`
 * criteria 25 to 28). */
export interface InlineCheck {
  /** Changes with every request, so the block starts over (the 400 ms before Discard, the focus). */
  id: number;
  kind: ReplacingKind;
  origin: Origin;
  /** The view to return to on Cancel when the check was raised from outside the File tab. */
  previous: { tab: string; open: boolean } | null;
  /** What a Restore would open, for its sentence (`specs/0136-autosave-and-restore`). */
  subject?: string;
}

interface PendingCheck extends InlineCheck {
  action: Action;
}

/** The open project: the file it was saved to or opened from, if any. */
export interface ProjectInfo {
  fileName: string | null;
  path: string | null;
  /** The name Save offers for a project that has no file yet, such as one opened from an SVG
   * ("poster.curvyo", `specs/0024-svg-import-export` criterion 2). */
  suggestedName?: string | null;
  /** The SVG the project was opened from ("poster.svg"): the name Export SVG… offers
   * (`specs/0024-svg-import-export` criterion 4). */
  sourceSvg?: string | null;
  /** Another program removed the open file (`specs/0095-workspace` criterion 7). */
  missing?: boolean;
  /** Another member deleted the open shared document while it has unsaved changes: the status
   * line says so ("Deleted by Ben. Save as to keep it.", criterion 40). */
  deletedStatus?: string;
}

export interface ProjectApi {
  info: ProjectInfo;
  /** A dialog that decides the project's fate is open: the unsaved check, or the host's Open or
   * Save as dialog; the pen window waits meanwhile (`specs/0158-pen-display` slice 2a
   * criterion 13). */
  fateOpen: boolean;
  /** The project has changes that no saved file holds; for a cloud document, edits that are
   * unsent (`lib/unsentEdits.ts`, criterion 51 f to j). */
  dirty: boolean;
  /** The status line of a cloud document reads "In sync" (`ux-notes.md` 18.14). */
  inSync: boolean;
  /** Resolves once no edit of the open cloud document is in flight within its grace (18.14: a
   * trigger waits for the acknowledgement, with nothing shown). */
  settleUnsent: () => Promise<void>;
  /** The check on screen, or `null`. */
  check: InlineCheck | null;
  /** The running-job check of the window close, or `null` (`specs/0169` criterion 4). */
  jobCheck: JobCheck | null;
  /** Cancel in the job check: the app stays open. */
  cancelJobCheck: () => void;
  /** Keep running: the app closes, the job and the connector run on. */
  keepRunning: () => void;
  /** Stop job: the app closes once the connector reports the job stopped. */
  stopJob: () => void;
  /** A button of the File tab was pressed. */
  press: (command: FileCommandName) => void;
  /** The Template button (`specs/0046-document-shapes` criterion 19): the file dialog, then the
   * file's outlines as guides. It never replaces the project and raises no check. */
  loadTemplate: () => void;
  /** The Import button and Ctrl+I (`specs/0058-bitmap-import` criteria 1 to 5): the file dialog
   * (or the dropped files), then each file by its content as an image or an SVG layer, in one
   * step, selected. It never replaces the project. */
  importFiles: (dropped?: DroppedFiles) => void;
  /** Ctrl+V of an image (`specs/0087-image-clipboard-and-drop` criteria 1, 2, 5, 7, 8): the
   * clipboard's file through the same import, centred on `at` (the pointer over the canvas) or,
   * with `null`, on the view centre; one step "Paste image". */
  pasteImage: (file: ImportFile, at: { x: number; y: number } | null) => void;
  /** Ctrl+V of files the clipboard named as local paths, read by the desktop host
   * (`specs/0087-image-clipboard-and-drop` criterion 6, lead decision 2026-10-29): the same
   * import, placed as a paste, one step. */
  pasteFiles: (files: ImportFile[], at: { x: number; y: number } | null) => void;
  /** Save in the check: the action goes on after a successful save. */
  saveFromCheck: () => void;
  /** Discard in the check: the action goes on and the changes are dropped. */
  discard: () => void;
  /** Cancel or Escape in the check. */
  cancel: () => void;
  /** Save, as the File tab's button. */
  save: () => void;
  /** Save, awaited: `"saved"`, `"cancelled"` or `"failed"`. */
  saveNow: () => Promise<"saved" | "cancelled" | "failed">;
  /** Where Save of a project no file holds goes instead of the host (`specs/yccg-cloud` c1 UX
   * pass 5, N19: into the open cloud workspace, never a download): `route` answers the save, or
   * `null` when it does not take it. `null` ends the route. */
  routeSave: (route: (() => Promise<"saved" | "cancelled" | "failed"> | null) | null) => void;
  /** A workspace action that replaces or ends the open project (`specs/0095-workspace` criteria
   * 9, 17, 21): the unsaved-changes check when needed, then `then`. Cancel calls `refocus`. */
  replaceThen: (
    ends: ReplacingKind,
    then: () => Promise<void> | void,
    refocus?: () => void,
    subject?: string,
  ) => boolean;
  /** Hears each save start (`"started"`) and its outcome; returns the unsubscribe. */
  watchSaves: (watcher: (event: SaveWatch) => void) => () => void;
  /** Opens a restored recovery copy (`specs/0136-autosave-and-restore` criterion 5) as an unsaved
   * project named `fileName` (`null` for Untitled): dirty, no file, Save asks where. Whether it
   * opened; a refusal raised the error dialog and the open project is untouched. */
  openRecovered: (bytes: Uint8Array, fileName: string | null) => Promise<boolean>;
  /** Opens the bytes of the workspace document at `path` (criterion 9); `title` is its place
   * ("Box job/Sides/Lid.curvyo"). Whether it opened; a refusal raised the error dialog. */
  openWorkspaceDocument: (
    path: string[],
    fileName: string,
    title: string,
    bytes: Uint8Array,
    held?: boolean,
  ) => Promise<boolean>;
  /** Replaces the project by an empty, never-saved one, as Close does after the check. */
  resetToEmpty: () => Promise<void>;
  /** A workspace switch: waits for a save in flight, then holds the project gate until the
   * release it resolves to (`specs/yccg-cloud/adrs.md` note 2026-12-17, decision 6). A save
   * asked meanwhile is refused. */
  holdForSwitch: () => Promise<() => void>;
  /** Whether the open project has no unsaved changes now. */
  isClean: () => boolean;
  /** The open file moved inside the workspace or was removed by another program (criteria 7,
   * 14, 16); the host's path follows the move by itself. */
  setFileState: (fileName: string, title: string, missing: boolean) => void;
  /** Another member deleted the open shared document (criterion 40): the status line's words,
   * empty to clear them. */
  setDeletedStatus: (text: string) => void;
  /** Export SVG… (`specs/0024-svg-import-export` criterion 4) with the File tab's switches; `mouse`
   * when a click pressed it (the focus then goes to the canvas). */
  exportSvg: (options: SvgExportOptions, mouse: boolean) => void;
}

/** A save started, or how it ended. */
export type SaveWatch = "started" | "saved" | "cancelled" | "failed";

interface ProjectDeps {
  editor: EditorSession;
  panelOpen: PanelOpenApi;
  panel: DocumentPanelApi;
  /** The existing error dialogs; their text is the host's or the session's. The title of the
   * open dialog is "Can't open project" unless one is given. */
  onOpenError: (message: string, title?: string) => void;
  onSaveError: (message: string) => void;
  /** Runs before the app quits: the project's recovery copy goes (`specs/0136-autosave-and-restore`
   * criterion 3). */
  onQuit?: () => Promise<void> | void;
  /** The job that runs on the connector of this computer: closing asks first
   * (`specs/0169` criterion 4). */
  localJob?: LocalJobApi;
  /** The bytes of a Save were written and the project marked saved: a workspace document writes
   * its registers into the workspace list (`specs/yccg-cloud` c1 criterion 45b), with the
   * container's `thumbnail.png` the save joined in (`null`: none; c2 criterion 46). */
  onSaved?: (bytes: Uint8Array, thumbnail: Uint8Array | null) => void;
  /** Discard's action ran: a cloud document it did not leave is opened again from its file, so
   * its discarded edits leave the canvas too (`specs/yccg-cloud` c1 fix round 11, N42). */
  afterDiscard?: () => Promise<void> | void;
}

const SAVE_FAILED = "This project couldn't be saved.";
const DEFAULT_FILE_NAME = "Untitled.curvyo";

/** The title of the error dialog of Export SVG… (`0024` `ux-notes.md`, "Error dialog"). */
const EXPORT_FAILED_TITLE = "Can't export drawing";

/** The titles of the error dialog for Open… and Import SVG… (`0024` UX notes). */
const OPEN_FILE_TITLE = "Can't open file";

/** From this size on, a notice says the file is being read (`0024` UX notes, "Large files"). */
const BUSY_NOTICE_BYTES = 1024 * 1024;

/** The name Save offers for a project opened from `fileName`: the same name with `.curvyo`. */
function savedNameOf(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  return `${dot > 0 ? fileName.slice(0, dot) : fileName}.curvyo`;
}

/** Runs `work` with the page busy (`0024` criterion 7): the cursor `wait`, `aria-busy` on the
 * root so input and chords wait, one frame painted first, and from 1 MiB a notice. */
async function whileBusy<T>(
  editor: EditorSession,
  bytes: number,
  notice: string,
  work: () => Promise<T> | T,
): Promise<T> {
  const root = document.documentElement;
  if (bytes >= BUSY_NOTICE_BYTES) {
    editor.showHistoryNotice(notice, 600_000);
  }
  root.setAttribute("aria-busy", "true");
  root.style.cursor = "wait";
  await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  try {
    return await work();
  } finally {
    root.removeAttribute("aria-busy");
    root.style.cursor = "";
    if (bytes >= BUSY_NOTICE_BYTES) {
      editor.showHistoryNotice("", 1);
    }
  }
}

/** Whether keyboard focus is in a field whose edit commits when it loses focus. */
function isTextField(element: Element | null): element is HTMLElement {
  return element instanceof HTMLElement && element.matches('input, textarea, [contenteditable=""], [contenteditable="true"]');
}

/**
 * The open project in the page (`specs/0051-sidebar-and-no-menu/`, `adrs.md` decisions 3, 5, 7):
 * its file, the mirror of the session's dirty flag that the title, the File tab and the host
 * follow, and New, Open, Save, Save as, Close and Quit. `press` (the buttons), the file chords,
 * the window close and a file the operating system hands over all end in the
 * one place that reads the dirty state and raises the inline check. The rules (the chord table
 * and its gate, the dirty flag) are the session's; this hook runs the commands and keeps the host
 * told.
 */
export function useProject(deps: ProjectDeps): ProjectApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });

  const [info, setInfoState] = useState<ProjectInfo>({ fileName: null, path: null });
  const infoRef = useRef(info);
  const setInfo = useCallback((next: ProjectInfo) => {
    infoRef.current = next;
    setInfoState(next);
  }, []);

  const [dirty, setDirty] = useState(false);
  const viewOnly = useViewOnly();
  const dirtyRef = useRef(false);
  /** The unsent rule's memory and last read (`lib/unsentEdits.ts`). */
  const unsentRef = useRef(initialUnsent);
  const unsentKind = useRef<UnsentKind>("none");
  const [inSync, setInSync] = useState(false);
  /** `beforeunload` cannot wait: it counts an edit in flight too (18.14). */
  const [atRisk, setAtRisk] = useState(false);

  const [check, setCheckState] = useState<PendingCheck | null>(null);
  const checkRef = useRef<PendingCheck | null>(null);
  const setCheck = useCallback((next: PendingCheck | null) => {
    checkRef.current = next;
    setCheckState(next);
  }, []);
  const checkCounter = useRef(0);
  /** The host's Open or Save as dialog is up (criterion 13 of `0158` slice 2a). */
  const [dialogOpen, setDialogOpen] = useState(false);

  /** An Open or Save dialog is up, or a write is running: its answer belongs to the project that
   * was open when it started, so nothing that ends that project starts meanwhile. */
  const busy = useRef(createBusyGate()).current;
  /** Who hears each save start and end (the workspace switch, `lib/workspaceSwitch.ts`). */
  const saveWatchers = useRef(new Set<(event: SaveWatch) => void>());
  /** The route of Save for a project no file holds (`routeSave`). */
  const saveRouteRef = useRef<(() => Promise<"saved" | "cancelled" | "failed"> | null) | null>(null);
  const tellSave = useCallback((event: SaveWatch) => {
    for (const watcher of saveWatchers.current) {
      watcher(event);
    }
  }, []);
  const quittingRef = useRef(false);

  /** Re-reads the session's dirty flag and, when it changed, tells the host and the page title.
   * Runs every frame, before the paint of the frame in which a commit landed, so the title and the
   * dot change with the canvas (criterion 31). */
  const refreshDirty = useCallback(() => {
    // View only is read from the session in the same pass; the title follows it.
    const notice = parseViewOnly(depsRef.current.editor.getSession()?.view_only_notice() ?? "");
    const changedViewOnly = isViewOnly() !== (notice !== null);
    setViewOnly(notice);
    if (changedViewOnly) {
      void invoke("set_view_only", { viewOnly: notice !== null }).catch(() => undefined);
    }
    const read = readSessionUnsent(depsRef.current.editor.getSession(), unsentRef.current, Date.now());
    unsentRef.current = read.memory;
    unsentKind.current = read.kind;
    setInSync(read.inSync);
    setAtRisk(read.kind !== "none");
    const next = read.kind === "unsent";
    if (next === dirtyRef.current) {
      return;
    }
    dirtyRef.current = next;
    setDirty(next);
    void invoke("set_dirty", { dirty: next }).catch(() => undefined);
    if (!isTauri) {
      document.title = projectTitle(titleNameOf(infoRef.current.fileName, infoRef.current.path), next, isViewOnly());
    }
  }, []);

  const settleUnsent = useCallback(async () => {
    await waitForUnsent(
      () => {
        refreshDirty();
        return unsentKind.current;
      },
      () => new Promise((resolve) => window.setTimeout(resolve, UNSENT_POLL_MS)),
    );
  }, [refreshDirty]);

  useEffect(() => {
    // The next frame is scheduled first: a read that throws must not end dirty tracking, without
    // which the host is never told and a window close is never held.
    let frame = requestAnimationFrame(function tick() {
      frame = requestAnimationFrame(tick);
      refreshDirty();
    });
    // A hidden or minimised window gets no frames, and a commit just before it hid would never be
    // reported: the change of visibility reads once more, and a slow timer covers an engine that
    // does not tell.
    const onVisibility = () => refreshDirty();
    document.addEventListener("visibilitychange", onVisibility);
    const timer = window.setInterval(refreshDirty, 1000);
    return () => {
      cancelAnimationFrame(frame);
      document.removeEventListener("visibilitychange", onVisibility);
      window.clearInterval(timer);
    };
  }, [refreshDirty]);

  // The browser's tab title follows the file name too; the desktop host sets the window title.
  useEffect(() => {
    if (!isTauri) {
      document.title = projectTitle(titleNameOf(info.fileName, info.path), dirty, viewOnly !== null);
    }
  }, [info.fileName, info.path, dirty, viewOnly]);

  // The one popup the page cannot avoid: reloading or closing it with unsaved changes. It is
  // registered only while dirty, in the desktop build too (a WebView2 reload is seen by no host
  // event), and Quit switches it off first.
  useEffect(() => {
    if (!atRisk) {
      return undefined;
    }
    const onUnload = (event: BeforeUnloadEvent) => {
      if (quittingRef.current) {
        return;
      }
      event.preventDefault();
      event.returnValue = "";
    };
    window.addEventListener("beforeunload", onUnload);
    return () => window.removeEventListener("beforeunload", onUnload);
  }, [atRisk]);

  // ---- the actions -------------------------------------------------------------------------

  /** Parses `bytes` as the new live session and only on success tells the host to treat `path` as
   * the project's path (`0001` criterion 7: a refusal never touches the open project). */
  const openBytes = useCallback(
    async (path: string, bytes: number[]) => {
      const { editor, onOpenError } = depsRef.current;
      const name = baseName(path);
      let opened: OpenFileResult;
      // The next Open closes the report of a LightBurn import (`specs/0179` ux-notes L2).
      setImportReport(null);
      try {
        opened = await whileBusy(editor, bytes.length, svg_busy_notice(true, name), () =>
          editor.openFile(new Uint8Array(bytes), name),
        );
      } catch (error) {
        onOpenError(String(error), OPEN_FILE_TITLE);
        return;
      }
      if (opened.imported) {
        // A LightBurn project went into the open document: its path and title stay
        // (`specs/0179-lbrn2-import` Frage 561 A); a refusal is the Open dialog's.
        if (opened.error !== "") {
          onOpenError(opened.error, OPEN_FILE_TITLE);
        }
        setImportReport(opened.report);
        return;
      }
      const openedNotice = withGradientNotice(editor.getSession(), opened.notice);
      if (openedNotice !== "") editor.showHistoryNotice(openedNotice);
      if (opened.svg) {
        // An SVG is an untitled project that no saved file holds (`0024` criterion 2): the host
        // forgets any path, and Save asks where, offering the SVG's name.
        await invoke("reset_project").catch(() => undefined);
        setInfo({ fileName: null, path: null, suggestedName: savedNameOf(name), sourceSvg: name });
        return;
      }
      await invoke("confirm_project_opened", { path }).catch(() => {
        /* The window title falls behind, but the document itself opened fine. */
      });
      setInfo({ fileName: name, path });
      // A file shared on its own by an older build opens local, with one notice (`specs/0105`).
      if (opened.notice !== "") {
        editor.showHistoryNotice(opened.notice, 8000);
      }
    },
    [setInfo],
  );

  const openWorkspaceDocument = useCallback(
    async (path: string[], fileName: string, title: string, bytes: Uint8Array, held = false) => {
      // A switch holds the gate already (`holdForSwitch`) and opens under it.
      if (!held && !busy.enter()) {
        return false;
      }
      const { editor, onOpenError } = depsRef.current;
      try {
        // Switching from the tree or the cloud list keeps the File tab shown.
        const opened = await whileBusy(editor, bytes.length, svg_busy_notice(true, fileName), () =>
          editor.openFile(bytes, fileName, true),
        );
        const workspaceNotice = withGradientNotice(editor.getSession(), opened.notice);
        if (workspaceNotice !== "") editor.showHistoryNotice(workspaceNotice);
        // A file shared on its own by an older build opens local, with one notice (`specs/0105`).
        if (opened.notice !== "") {
          editor.showHistoryNotice(opened.notice, 8000);
        }
      } catch (error) {
        onOpenError(String(error), OPEN_FILE_TITLE);
        return false;
      } finally {
        if (!held) {
          busy.leave();
        }
      }
      await invoke("confirm_workspace_document_opened", { path }).catch(() => undefined);
      setInfo({ fileName, path: title });
      return true;
    },
    [busy, setInfo],
  );

  const openRecovered = useCallback(
    async (bytes: Uint8Array, fileName: string | null) => {
      if (!busy.enter()) {
        return false;
      }
      const { editor, onOpenError } = depsRef.current;
      try {
        await whileBusy(editor, bytes.length, svg_busy_notice(true, fileName ?? "Untitled"), () =>
          editor.openRecovered(bytes),
        );
      } catch (error) {
        onOpenError(String(error), OPEN_FILE_TITLE);
        return false;
      } finally {
        busy.leave();
      }
      // An unsaved project no file holds: the host forgets any path, and Save asks where.
      await invoke("reset_project").catch(() => undefined);
      setInfo({ fileName, path: null, suggestedName: fileName });
      return true;
    },
    [busy, setInfo],
  );

  const setFileState = useCallback(
    (fileName: string, title: string, missing: boolean) => {
      const current = infoRef.current;
      if (current.fileName === fileName && current.path === title && (current.missing ?? false) === missing) {
        return;
      }
      setInfo({ ...current, fileName, path: title, missing });
    },
    [setInfo],
  );

  const openFlow = useCallback(async () => {
    if (!busy.enter()) {
      return;
    }
    try {
      setDialogOpen(true);
      const picked = await invoke<OpenPayload | null>("pick_project", { kind: "open" }).finally(
        () => setDialogOpen(false),
      );
      if (!picked) {
        return;
      }
      if (picked.kind === "io_error") {
        depsRef.current.onOpenError(picked.message, OPEN_FILE_TITLE);
        return;
      }
      await openBytes(picked.path, picked.bytes);
    } catch (error) {
      depsRef.current.onOpenError(String(error));
    } finally {
      busy.leave();
    }
  }, [busy, openBytes]);

  const loadTemplate = useCallback(async () => {
    if (!busy.enter()) {
      return;
    }
    const { editor, onOpenError } = depsRef.current;
    try {
      const picked = await invoke<OpenPayload | null>("pick_project", { kind: "template" });
      if (!picked) {
        return;
      }
      if (picked.kind === "io_error") {
        onOpenError(picked.message);
        return;
      }
      const shown = templateOutcome(editor.loadTemplate(new Uint8Array(picked.bytes)));
      if ("notice" in shown) {
        editor.showHistoryNotice(shown.notice);
      } else {
        onOpenError(shown.error);
      }
    } catch (error) {
      onOpenError(String(error));
    } finally {
      busy.leave();
    }
  }, [busy]);

  const importFiles = useCallback(
    async (dropped?: DroppedFiles | { files: ImportFile[]; at: { x: number; y: number } | null }, origin?: ImportOrigin) => {
      if (!busy.enter()) {
        return;
      }
      const { editor, onOpenError } = depsRef.current;
      const button = () => document.querySelector<HTMLElement>("[data-import-button]");
      // The next Import or drop closes the report of a LightBurn import (`specs/0179` L2).
      setImportReport(null);
      const root = document.documentElement;
      try {
        let files: ImportFile[];
        if (dropped) {
          files = dropped.files;
        } else {
          const picked = await invoke<OpenPayload[]>("pick_import_files");
          if (!picked || picked.length === 0) {
            // Cancelled: the focus returns to the button, nothing is shown.
            button()?.focus();
            return;
          }
          // A file the host could not read is read as no bytes: it is reported as refused.
          files = picked.map((file) =>
            file.kind === "bytes"
              ? { name: baseName(file.path), bytes: new Uint8Array(file.bytes) }
              : { name: "", bytes: new Uint8Array() },
          );
        }
        root.setAttribute("aria-busy", "true");
        root.style.cursor = "wait";
        const from: ImportOrigin = origin ?? (dropped ? "drop" : "picker");
        editor.importBegin(from, dropped ? dropped.at : null);
        for (const [index, file] of files.entries()) {
          const busyNotice = import_busy_notice(file.bytes, file.name, index + 1, files.length);
          // A paste has no file name to show (UX notes §2).
          const notice = busyNotice && from === "paste" ? clipboard_notice("pasting", "") : busyNotice;
          if (notice) {
            editor.showHistoryNotice(notice, 600_000);
          }
          // One painted frame before each read: the cursor and the notice show (UX notes,
          // "Busy state").
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
          if (file.tooLarge !== undefined) {
            editor.importAddTooLarge(file.name, file.tooLarge);
          } else {
            editor.importAdd(file.bytes, file.name);
          }
        }
        const outcome = await editor.importFinish();
        const outcomeNotice = withGradientNotice(editor.getSession(), outcome.notice ?? "");
        if (outcomeNotice) {
          editor.showHistoryNotice(
            outcomeNotice,
            outcome.alert ? 5000 : undefined,
            "canvas",
            outcome.alert ? "alert" : "status",
          );
        } else {
          editor.showHistoryNotice("", 1);
        }
        // A refused LightBurn project is the Open dialog's; its report stays until OK (`specs/0179`).
        if (outcome.error !== "") {
          onOpenError(outcome.error, OPEN_FILE_TITLE);
        }
        setImportReport(outcome.report);
        if (outcome.imported > 0) {
          // The new objects are selected: arrows, S and Delete act on them at once.
          editor.containerRef.current?.focus();
        }
      } catch (error) {
        editor.showHistoryNotice(String(error), 5000, "canvas", "alert");
      } finally {
        root.removeAttribute("aria-busy");
        root.style.cursor = "";
        busy.leave();
      }
    },
    [busy],
  );

  const exportSvg = useCallback(
    async (options: SvgExportOptions, mouse: boolean) => {
      const { editor, onOpenError } = depsRef.current;
      const session = editor.getSession();
      if (!session || !busy.enter()) {
        return;
      }
      const button = () => document.querySelector<HTMLElement>("[data-export-svg]");
      const settle = () => (mouse ? editor.containerRef.current?.focus() : button()?.focus());
      const root = document.documentElement;
      try {
        // Selection only with nothing selected: no dialog, no file (criterion 131).
        if (options.selectionOnly && session.selection_count() === 0) {
          editor.showHistoryNotice(svg_export_nothing_selected(), 3000);
          return;
        }
        const info = infoRef.current;
        let fileName = svg_export_name(info.sourceSvg ?? "", info.fileName ?? "");
        if (isTauri) {
          const picked = await invoke<string | null>("pick_svg_export_path", {
            suggestedName: fileName,
          });
          if (!picked) {
            // Cancelled: nothing shown, nothing written, the focus stays on the button.
            button()?.focus();
            return;
          }
          fileName = picked;
        }
        const busyState = session.export_object_count() >= svg_export_busy_objects();
        if (busyState) {
          editor.showHistoryNotice(svg_export_busy_notice(fileName), 600_000);
          root.setAttribute("aria-busy", "true");
          root.style.cursor = "wait";
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
        }
        const answer = parseSvgExportAnswer(
          session.export_svg(
            options.textAsPaths,
            options.strokesAsPaths,
            options.selectionOnly,
            options.activePageOnly,
          ),
        );
        if (answer.kind === "nothing-selected") {
          editor.showHistoryNotice(svg_export_nothing_selected(), 3000);
          return;
        }
        if (answer.kind === "unsupported-extended-path") {
          onOpenError("SVG export cannot represent some curves or variable stroke widths in the export. Spiro curves may still be computing or may have failed; try again after the preview is ready.", EXPORT_FAILED_TITLE);
          return;
        }
        if (isTauri) {
          try {
            fileName = await invoke<string>("write_svg_export", { text: answer.text });
          } catch (error) {
            editor.showHistoryNotice("", 1);
            onOpenError(String(error), EXPORT_FAILED_TITLE);
            return;
          }
        } else {
          downloadSvg(fileName, answer.text);
        }
        const notice = parseTimedNotice(
          svg_export_notice(fileName, !isTauri, answer.objects, answer.kept),
        );
        // A shared document's export names the version it was made from (`0092` criterion 29).
        const version = session.export_version_note();
        editor.showHistoryNotice(version ? `${notice.text} ${version}` : notice.text, notice.ms);
        settle();
      } catch (error) {
        onOpenError(String(error), EXPORT_FAILED_TITLE);
      } finally {
        root.removeAttribute("aria-busy");
        root.style.cursor = "";
        busy.leave();
      }
    },
    [busy],
  );

  const resetProject = useCallback(async (keepFileTab = false) => {
    // The host hears "clean" only once the new session exists: if the attach fails, the project is
    // still the old one.
    await depsRef.current.editor.newProject(keepFileTab);
    await invoke("reset_project").catch(() => undefined);
    setInfo({ fileName: null, path: null });
  }, [setInfo]);

  const quit = useCallback(async () => {
    quittingRef.current = true;
    // Whatever ended the project (Discard, a Save, nothing to lose) ended its recovery copy too:
    // it must not be offered as a crash at the next start.
    await Promise.resolve(depsRef.current.onQuit?.()).catch(() => undefined);
    try {
      await invoke("quit_app");
    } catch {
      quittingRef.current = false;
    }
  }, []);

  const jobs = useJobCheck(deps, quit);
  const raiseJobCheck = jobs.raise;

  const runAction = useCallback(
    async (action: Action) => {
      switch (action.kind) {
        case "new":
          await resetProject();
          break;
        case "close":
          await resetProject();
          // Close of the project to the start state closes the pen window (`0158` 2a crit. 12).
          await closePenWindow().catch(() => undefined);
          break;
        case "open":
          await openFlow();
          break;
        case "handover":
          await openBytes(action.path, action.bytes);
          break;
        case "quit":
          // A job on the local connector asks first, after the unsaved check (criterion 4).
          if (!raiseJobCheck()) await quit();
          break;
        case "then":
          await action.then();
          break;
      }
    },
    [openBytes, openFlow, quit, raiseJobCheck, resetProject],
  );

  /** Save and Save as: `"saved"` once the bytes are written, `"cancelled"` when the maker closed
   * the dialog, `"failed"` after the error dialog was raised. */
  const save = useCallback(
    async (saveAs: boolean): Promise<"saved" | "cancelled" | "failed"> => {
      // A project no file holds, in an open cloud workspace, is stored there (N19).
      const routed = !saveAs && !infoRef.current.path ? (saveRouteRef.current?.() ?? null) : null;
      if (routed) {
        return routed;
      }
      if (!busy.enter()) {
        return "cancelled";
      }
      const { editor, onSaveError } = depsRef.current;
      let outcome: "saved" | "cancelled" | "failed" = "failed";
      tellSave("started");
      try {
        const suggestedName = infoRef.current.suggestedName ?? null;
        // A workspace document's file takes part: what the workspace's runner wrote into it stays
        // (c1 fix round 12, N47).
        const session = editor.getSession();
        const replaces = !saveAs && infoRef.current.path !== null && session?.is_workspace_document() === true;
        // The container's `thumbnail.png` as joined: its sealed blob goes to the cloud (c2, 46).
        let thumbnail: Uint8Array | null = null;
        const bytes = await joinedPack({
          read: () =>
            replaces ? invoke<ArrayBuffer>("read_saved_project").then(answerBytes, () => null) : Promise.resolve(null),
          join: (file) => session?.workspace_join_file(file) ?? true,
          pack: async () => {
            const packed = editor.packProject();
            // The thumbnail and the page pictures of the library are joined in one pass by the
            // wasm (`specs/0095` criterion 6, `specs/0137` criterion 2); the host writes the bytes.
            thumbnail = await editor.renderThumbnail();
            return editor.withPagePictures(packed, thumbnail);
          },
        }).catch(() => null);
        if (!bytes) {
          onSaveError(SAVE_FAILED);
          return "failed";
        }
        // Without a path the host's Save as dialog asks where: the pen window waits meanwhile.
        const dialog = saveAs || !infoRef.current.path;
        if (dialog) setDialogOpen(true);
        const written = await invoke<SaveOutcome>("save_project_bytes", {
          bytes: Array.from(bytes),
          saveAs,
          fileName: infoRef.current.fileName ?? suggestedName ?? DEFAULT_FILE_NAME,
          suggestedName,
        }).finally(() => {
          if (dialog) setDialogOpen(false);
        });
        if (written.kind === "cancelled") {
          outcome = "cancelled";
          return outcome;
        }
        if (written.kind === "failed") {
          onSaveError(written.message);
          return outcome;
        }
        editor.markSaved();
        depsRef.current.onSaved?.(bytes, thumbnail);
        refreshDirty();
        // A Save writes the same file: a workspace document keeps its place in the tree (its
        // title), so the tree still knows it is open; Save as names the new file.
        setInfo({ fileName: written.file_name, path: saveAs ? written.path : (infoRef.current.path ?? written.path) });
        // No notice for a successful save: the title and the clean marker are the feedback
        // (customer rule of 2026-10-31).
        outcome = "saved";
        return outcome;
      } catch (error) {
        onSaveError(typeof error === "string" ? error : SAVE_FAILED);
        return "failed";
      } finally {
        busy.leave();
        tellSave(outcome);
      }
    },
    [busy, refreshDirty, setInfo, tellSave],
  );

  // ---- the check ---------------------------------------------------------------------------

  /** The one place that reads the dirty state: a clean project runs the action, a dirty one
   * raises the check in the File tab (criteria 25 to 28). */
  const request = useCallback(
    function ask(action: Action, origin: Origin): boolean {
      // A dialog or a write is running: this action waits for the maker to ask again (`false`).
      if (busy.isBusy()) {
        return false;
      }
      // A commit of this very frame counts: the flag is read now, not at the last frame.
      refreshDirty();
      if (unsentKind.current === "in-flight") {
        // An edit of a connected cloud document waits for its acknowledgement, at most until its
        // grace ends, with nothing shown; then the action goes on or the check shows (18.14).
        void settleUnsent().then(() => {
          if (!busy.isBusy()) {
            ask(action, origin);
          }
        });
        return true;
      }
      if (!dirtyRef.current) {
        void runAction(action);
        return true;
      }
      const { panelOpen, panel } = depsRef.current;
      const inFileTab = panelOpen.isOpen() && panel.view.activeTab === "file";
      // A second request keeps the view the first one found; Cancel returns to it.
      const previous =
        checkRef.current?.previous ??
        (inFileTab ? null : { tab: panel.view.activeTab, open: panelOpen.isOpen() });
      checkCounter.current += 1;
      const kind = action.kind === "then" ? action.ends : action.kind;
      const subject = action.kind === "then" ? action.subject : undefined;
      setCheck({ id: checkCounter.current, kind, origin, previous, action, subject });
      if (!inFileTab) {
        // Not the maker's choice: the saved hidden or shown state stays as it was.
        panelOpen.setOpen(true, false);
        panel.pressTab("file");
      }
      return true;
    },
    [busy, refreshDirty, runAction, setCheck, settleUnsent],
  );

  const saveFromCheck = useCallback(async () => {
    const pending = checkRef.current;
    if (!pending) {
      return;
    }
    const result = await save(false);
    if (result === "saved") {
      // A second request may have replaced the first while the dialog was up.
      const current = checkRef.current ?? pending;
      setCheck(null);
      await runAction(current.action);
    } else if (result === "failed") {
      // A failed write drops the action: the project stays open and dirty.
      setCheck(null);
    }
    // A cancelled dialog leaves the block showing and the action pending.
  }, [runAction, save, setCheck]);

  const discard = useCallback(() => {
    const pending = checkRef.current;
    if (!pending || busy.isBusy()) {
      return;
    }
    // A cloud document's edits the room has not had are never sent (criterion 51 h); the rest
    // is the room's already.
    depsRef.current.editor.getSession()?.workspace_discard_unsent();
    setCheck(null);
    void runAction(pending.action).then(() => depsRef.current.afterDiscard?.());
  }, [busy, runAction, setCheck]);

  const cancel = useCallback(() => {
    const pending = checkRef.current;
    if (!pending) {
      return;
    }
    setCheck(null);
    const { panelOpen, panel, editor } = depsRef.current;
    if (pending.previous) {
      if (!panel.pressTab(pending.previous.tab)) {
        panel.pressTab("document");
      }
      if (!pending.previous.open) {
        panelOpen.setOpen(false, false);
      }
    }
    // The buttons come back with the focus on the one that was pressed, or on the canvas.
    window.setTimeout(() => {
      const origin = pending.origin;
      if (origin !== "outside" && "refocus" in origin) {
        origin.refocus();
        return;
      }
      const button =
        origin !== "outside" && depsRef.current.panelOpen.isOpen()
          ? document.querySelector<HTMLElement>(`[data-file-command="${origin.button}"]`)
          : null;
      (button ?? editor.containerRef.current)?.focus();
    }, 0);
  }, [setCheck]);

  // The check lives in the File tab. Leaving the tab or hiding the body drops it without
  // writing anything, as every inline confirm does when the maker moves on.
  const inFileTab = deps.panelOpen.open && deps.panel.view.activeTab === "file";
  useEffect(() => {
    if (check && !inFileTab) {
      setCheck(null);
    }
  }, [check, inFileTab, setCheck]);

  // ---- the commands ------------------------------------------------------------------------

  const run = useCallback(
    (command: FileCommandName, origin: Origin) => {
      if (checkRef.current && (command === "save" || command === "save-as")) {
        // Ctrl+S and Ctrl+Shift+S while the check shows press its Save.
        void saveFromCheck();
        return;
      }
      // View only: Save and Save as are off; the key shows the refusal (ADR dqvc decision 3).
      if (isViewOnly() && (command === "save" || command === "save-as")) {
        refuseViewOnly();
        return;
      }
      switch (command) {
        case "new":
          request({ kind: "new" }, origin);
          break;
        case "open":
          request({ kind: "open" }, origin);
          break;
        case "close":
          request({ kind: "close" }, origin);
          break;
        case "quit":
          if (isTauri) {
            request({ kind: "quit" }, origin);
          }
          break;
        case "save":
          void save(false);
          break;
        case "save-as":
          void save(true);
          break;
        case "import":
          void importFiles();
          break;
      }
    },
    [importFiles, request, save, saveFromCheck],
  );

  const press = useCallback(
    (command: FileCommandName) => run(command, { button: command }),
    [run],
  );

  // The file chords: one listener for every focus. The table, the typed-character match and the
  // gate are the session's; a text field commits its edit when it loses focus, and then the
  // action runs, so the saved file has the typed value (criteria 32 and 33).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const { editor } = depsRef.current;
      const session = editor.getSession();
      if (!session) {
        return;
      }
      // An error dialog is up: the keys wait for it.
      if (document.querySelector('[role="alertdialog"]')) {
        return;
      }
      const primary = MAC ? event.metaKey : event.ctrlKey;
      const blocked = event.isComposing || document.documentElement.hasAttribute("aria-busy");
      const name = session.file_chord(
        event.key,
        event.shiftKey,
        primary,
        event.altKey,
        event.repeat,
        blocked,
        PLATFORM,
      );
      if (name === "") {
        return;
      }
      // In a text field Ctrl+I stays with the field (`specs/0058-bitmap-import` criterion 3).
      if (name === "import" && isTextField(document.activeElement)) {
        return;
      }
      event.preventDefault();
      const field = isTextField(document.activeElement) ? document.activeElement : null;
      if (field) {
        field.blur();
        editor.containerRef.current?.focus();
      }
      run(name as FileCommandName, "outside");
      // A save leaves the maker where they typed; the other commands end or replace the project.
      if (field?.isConnected && (name === "save" || name === "save-as")) {
        field.focus();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [run]);

  // What the host sends: a file the operating system hands to the running app, the close of the
  // window while there are unsaved changes. A page that starts (a reload included) holds an empty
  // project, so the host forgets the path and dirty flag of the one before, and only then hands
  // over a file that came with the launch.
  useEffect(() => {
    invoke("reset_project")
      .catch(() => undefined)
      .then(() => invoke<OpenPayload | null>("take_pending_open"))
      .then((pending) => {
        if (!pending) {
          return;
        }
        if (pending.kind === "bytes") {
          request({ kind: "handover", path: pending.path, bytes: pending.bytes }, "outside");
        } else {
          depsRef.current.onOpenError(pending.message);
        }
      })
      .catch(() => {
        /* Nothing pending is indistinguishable from an unreachable host. */
      });
    const unlisteners = [
      listen<OpenBytesPayload>("open-bytes", (event) =>
        request(
          { kind: "handover", path: event.payload.path, bytes: event.payload.bytes },
          "outside",
        ),
      ),
      listen<OpenErrorPayload>("open-error", (event) =>
        depsRef.current.onOpenError(event.payload.message),
      ),
      listen("close-requested", () => request({ kind: "quit" }, "outside")),
    ];
    return () => {
      for (const unlisten of unlisteners) {
        void unlisten.then((stop) => stop());
      }
    };
  }, [request]);

  const routeSave = useCallback((route: (() => Promise<"saved" | "cancelled" | "failed"> | null) | null) => {
    saveRouteRef.current = route;
  }, []);

  return {
    info,
    fateOpen: check !== null || jobs.check !== null || dialogOpen,
    dirty,
    inSync,
    settleUnsent,
    check,
    jobCheck: jobs.check,
    cancelJobCheck: jobs.cancel,
    keepRunning: jobs.keepRunning,
    stopJob: () => void jobs.stopJob(),
    press,
    loadTemplate: () => void loadTemplate(),
    importFiles: (dropped?: DroppedFiles) => void importFiles(dropped),
    pasteImage: (file: ImportFile, at: { x: number; y: number } | null) =>
      void importFiles({ files: [file], at }, "paste"),
    pasteFiles: (files: ImportFile[], at: { x: number; y: number } | null) =>
      void importFiles({ files, at }, "paste-files"),
    saveFromCheck: () => void saveFromCheck(),
    discard,
    cancel,
    exportSvg: (options: SvgExportOptions, mouse: boolean) => void exportSvg(options, mouse),
    save: () => void save(false),
    saveNow: () => save(false),
    routeSave,
    replaceThen: (ends: ReplacingKind, then: () => Promise<void> | void, refocus?: () => void, subject?: string) =>
      request({ kind: "then", ends, then, subject }, refocus ? { refocus } : "outside"),
    openRecovered,
    openWorkspaceDocument,
    resetToEmpty: () => resetProject(true),
    holdForSwitch: () => busy.acquire(),
    watchSaves: (watcher: (event: SaveWatch) => void) => {
      saveWatchers.current.add(watcher);
      return () => {
        saveWatchers.current.delete(watcher);
      };
    },
    isClean: () => readSessionUnsent(depsRef.current.editor.getSession(), unsentRef.current, Date.now()).kind !== "unsent",
    setFileState,
    setDeletedStatus: (text: string) => {
      const current = infoRef.current;
      if ((current.deletedStatus ?? "") !== text) {
        setInfo({ ...current, deletedStatus: text });
      }
    },
  };
}
