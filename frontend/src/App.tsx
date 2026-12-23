import { readPages } from "@/lib/pages";
import { blobThumbnail } from "@/lib/cloudThumbnails";
import { shrinkThumbnail } from "@/lib/pageThumbnail";
import { thumbnail_fits_blob } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { ownMachines } from "@/lib/addPagePlus";
import { RAIL_FREE_LEFT_PX } from "@/lib/guideText";
import { usePlaceOn } from "@/hooks/usePlaceOn";
import { useSketch } from "@/hooks/useSketch";
import { TooltipProvider } from "@/components/ui/tooltip";
import { DifferenceStatus } from "@/components/workbench/MachineDifferences";
import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";

import { Canvas } from "@/components/Canvas";
import { CanvasArea } from "@/components/CanvasArea";
import { FontPreview } from "@/components/fontPreview/FontPreview";
import { PenProbe } from "@/components/PenProbe";
import { LibraryPreview } from "@/components/LibraryPreview";
import { MILLIMETRES, barLengthOf } from "@/lib/barLength";
import { useLibraryPane } from "@/lib/libraryStore";
import { LibraryBrowser } from "@/components/libraryBrowser/LibraryBrowser";
import { useLibraryBrowser } from "@/hooks/useLibraryBrowser";
import { paneLayoutSize } from "@/lib/libraryBrowserLayout";
import { claimPane, registerPaneCloser, releasePane } from "@/lib/sidePaneStore";
import { useFontPreview } from "@/hooks/useFontPreview";
import { CanvasNotice } from "@/components/CanvasNotice";
import { ImportReportNotice } from "@/components/ImportReportNotice";
import { SlotReplaceNotice } from "@/components/SlotReplaceNotice";
import { ErrorDialog } from "@/components/ErrorDialog";
import { returnBarFocus, trackBarOpener } from "@/lib/barOpener";
import { NodeToolbar } from "@/components/NodeToolbar";
import { PenModeBar } from "@/components/PenModeBar";
import { PencilBar } from "@/components/PencilBar";
import { PropertiesPanel } from "@/components/panel/PropertiesPanel";
import { Rulers } from "@/components/Rulers";
import { CurveToBezierButton } from "@/components/CurveToBezierButton";
import { FixtureLockBar } from "@/components/FixtureLockBar";
import { selectedLockBar } from "@/lib/fixturesView";
import { SelectToolbar } from "@/components/SelectToolbar";
import { publishBarBox } from "@/hooks/useBarBox";
import { ContinueBar } from "@/components/ContinueBar";
import { CropBar } from "@/components/CropBar";
import { CropOverlay } from "@/components/CropOverlay";
import { WidthEditToggle } from "@/components/WidthEditToggle";
import { GeneratorsBar } from "@/components/GeneratorsBar";
import { QrCodeBar } from "@/components/QrCodeBar";
import { useQrCodeTool } from "@/hooks/useQrCodeTool";
import { ShapeToolbar } from "@/components/ShapeToolbar";
import { useBoxFromPath, useGeneratorKinds } from "@/hooks/useGenerators";
import { TextBar } from "@/components/TextBar";
import { TestCutBar, type TestCutApi, type TestCutView } from "@/components/TestCutBar";
import { TestGridBar } from "@/components/TestGridBar";
import { TraceBar } from "@/components/TraceBar";
import { TilingBar } from "@/components/TilingBar";
import { SimplifyBar } from "@/components/SimplifyBar";
import { RemoveSmallPathsBar } from "@/components/RemoveSmallPathsBar";
import { RoundCornersBar } from "@/components/RoundCornersBar";
import { SmartSimplifyBar } from "@/components/SmartSimplifyBar";
import { CentreLinesBar, CentreLinesButton } from "@/components/CentreLinesButton";
import { CENTRE_INFO_TAB } from "@/lib/centreLinesText";
import { CNC_INFO_TAB } from "@/lib/cncMaterialsText";
import { RecogniseBar } from "@/components/RecogniseBar";
import { useTraceInfo } from "@/hooks/useTraceInfo";
import { focusCurrentFont } from "@/lib/textText";
import { readMillKindsOpen, readRow2Open, readStitchKindsOpen, writeMillKindsOpen, writeRow2Open, writeStitchKindsOpen } from "@/lib/textBarRows";
import { setPreviewOpen } from "@/lib/fontPreviewStore";
import { createCursorPosition } from "@/lib/cursorPosition";
import { useWorkbenches } from "@/hooks/useWorkbenches";
import type { WorkbenchContext } from "@/workbenches/builtin";
import "@/workbenches/builtin";
import { activeKind, kindOptions, workbenchEntry } from "@/workbenches/registry";
import { HistoryPreviewFrame, HistoryPreviewLine } from "@/components/HistoryPreview";
import { ViewOnlyLine } from "@/components/ViewOnlyLine";
import { useViewOnly } from "@/lib/viewOnlyStore";
import { usePreviewState } from "@/lib/historyPreviewStore";
import { useRailCommands } from "@/hooks/useRailCommands";
import { useEditorSession } from "@/hooks/useEditorSession";
import { useClosePathState } from "@/hooks/usePenCue";
import { useDocumentPanel } from "@/hooks/useDocumentPanel";
import { usePanelOpen } from "@/hooks/usePanelOpen";
import { type RecoveryApi, useRecovery } from "@/hooks/useRecovery";
import { useProject } from "@/hooks/useProject";
import { useMainWindowLink } from "@/hooks/useWindowLink";
import { PenViewFrame } from "@/components/PenViewFrame";
import { useWorkspace } from "@/hooks/useWorkspace";
import { useWorkspaceSync } from "@/hooks/useWorkspaceSync";
import { useMembership } from "@/hooks/useMembership";
import { useDevices } from "@/hooks/useDevices";
import { useImageClipboard } from "@/hooks/useImageClipboard";
import { useCollaboration } from "@/hooks/useCollaboration";
import { useFixtures } from "@/hooks/useFixtures";
import { useLocalJob } from "@/hooks/useLocalJob";
import { useMachineRecords } from "@/hooks/useMachineRecords";
import { usePrintAndCut } from "@/hooks/usePrintAndCut";
import { useFixtureJobs } from "@/hooks/useFixtureJobs";
import { useOutput } from "@/hooks/useOutput";
import { useMaterials } from "@/hooks/useMaterials";
import { useTestGridTool } from "@/hooks/useTestGridTool";
import { useOperations } from "@/hooks/useOperations";
import { useOperationSettings } from "@/hooks/useOperationSettings";
import { useGradient } from "@/hooks/useGradient";
import { useOperationTools } from "@/hooks/useOperationTools";
import { useAdjustments } from "@/hooks/useAdjustments";
import { useCropBar } from "@/hooks/useCropBar";
import { continueFlow, useContinueFlow } from "@/lib/continueFlow";
import { useBeforeAfter } from "@/hooks/useBeforeAfter";
import { usePaneExclusion } from "@/hooks/usePaneExclusion";
import { BeforeAfterPane } from "@/components/beforeAfter/BeforeAfterPane";
import { SIZE_RANGE } from "@/lib/fontPreviewState";
import { CollaborationPill } from "@/components/CollaborationPill";
import { PresenceOverlay } from "@/components/PresenceOverlay";
import { RULER_THICKNESS_PX } from "@/lib/rulerDraw";
import { LicencesPane } from "@/components/LicencesPane";
import { CncPreviewPane } from "@/components/cnc3d/CncPreviewPane";
import { ToolChangePane } from "@/components/toolChange/ToolChangePane";
import { useToolChangePane } from "@/hooks/useToolChangePane";
import { useCncPanel } from "@/hooks/useCncPanel";
import { ErrorBoundary, PaneFailure } from "@/components/ui/ErrorBoundary";
import { MachinePane } from "@/components/machinePane/MachinePane";
import { useFramePage } from "@/hooks/useFramePage";
import { useMachinePane } from "@/hooks/useMachinePane";
import { MACHINE_PANE_MINIMUMS } from "@/lib/machinePaneStore";
import { CNC_PANE_MINIMUMS } from "@/lib/cncPanelView";
import { useLicencesPane } from "@/hooks/useLicencesPane";
import { isTauri, unsupportedReason } from "@/platform/host";
import { useHandwriting } from "@/hooks/useHandwriting";

/** The editor, or the reason this browser cannot run it. */
function App() {
  const [problem] = useState(() => (isTauri ? null : unsupportedReason()));
  if (problem) {
    return (
      <div role="alert" className="flex h-screen w-screen items-center justify-center p-8 text-center text-destructive">
        {problem}
      </div>
    );
  }
  return <Editor />;
}

function Editor() {
  const [cursor] = useState(createCursorPosition);
  const editor = useEditorSession(cursor.update);
  const gradient = useGradient(editor);
  const sketch = useSketch(editor);
  const workbenches = useWorkbenches(editor);
  const historyPreview = usePreviewState();
  const viewOnly = useViewOnly();
  const railCommands = useRailCommands(editor);
  const closePathState = useClosePathState(editor);
  const documentPanel = useDocumentPanel(editor);
  // The lengths of the operation bars in the display unit (`0172` criterion 99).
  const barLength = useMemo(() => {
    const session = editor.getSession();
    return session ? barLengthOf(session) : MILLIMETRES;
  }, [editor.getSession, documentPanel.view.unit]);
  const panelOpen = usePanelOpen(editor.getSession);
  const setPanelOpen = panelOpen.setOpen;
  useEffect(() => {
    if (sketch.view.workbench === "sketch" && sketch.view.edit_constraint) setPanelOpen(true);
  }, [sketch.view.workbench, sketch.view.edit_constraint, setPanelOpen]);
  const traceInfo = useTraceInfo(panelOpen, sketch.view.workbench === "vector" && editor.tool === "trace");
  // About centre lines is in the strip only while the Centre lines bar is open (`0117` UX §3.2).
  const centreInfo = useTraceInfo(panelOpen, sketch.view.workbench === "vector" && editor.tool === "node" && editor.centreLines.open, CENTRE_INFO_TAB);
  // About CNC materials is in the strip only while a CNC page is active (`specs/hhhm-cnc-materials` 6.2).
  const cncInfo = useTraceInfo(panelOpen, workbenches.view?.cnc != null, CNC_INFO_TAB);
  const [openError, setOpenError] = useState<{ message: string; title: string } | null>(null);
  const [saveErrorMessage, setSaveErrorMessage] = useState<string | null>(
    null,
  );
  // The Font button and Shift+Ctrl+T: the panel body, the Fonts tab, the current face row
  // (`specs/0074-text-objects` criterion 11).
  const showFonts = () => {
    panelOpen.setOpen(true);
    documentPanel.shortcut("fonts");
    focusCurrentFont();
  };
  // Row 2 of the Text controls, one per-user preference for the Text bar and the Select bar, read
  // once at startup (`specs/0084-text-bar-second-row` criterion 14).
  const [row2Open, setRow2Open] = useState(readRow2Open);
  // The Text tool's Handwriting mode (`specs/0158-pen-display` slice 6): the result is edited at
  // once in this window.
  const handwriting = useHandwriting(editor, true);
  const textRow2 = {
    open: row2Open,
    onToggle: () => {
      writeRow2Open(!row2Open);
      setRow2Open(!row2Open);
    },
  };
  // The Operation group's row 2 of rarer stitch kinds, its own per-user preference
  // (`specs/0160` `ux-notes.md` 20.2).
  const [kindsRow2Open, setKindsRow2Open] = useState(readStitchKindsOpen);
  const kindsRow2 = {
    open: kindsRow2Open,
    onToggle: () => {
      writeStitchKindsOpen(!kindsRow2Open);
      setKindsRow2Open(!kindsRow2Open);
    },
  };
  // A CNC page's rarer kinds are their own per-user preference (`specs/bn46` `ux-notes.md` 1.1).
  const [millRow2Open, setMillRow2Open] = useState(readMillKindsOpen);
  const millRow2 = {
    open: millRow2Open,
    onToggle: () => {
      writeMillKindsOpen(!millRow2Open);
      setMillRow2Open(!millRow2Open);
    },
  };
  const preview = useFontPreview({ node: editor.text.bar.sampleNode, sample: editor.text.bar.sample });
  // The Adjustments group of a selected picture and its Before and after pane (`specs/0135`); the
  // pane and the font preview share the canvas area's one side pane.
  const adjust = useAdjustments(editor);
  const cropBar = useCropBar(editor);
  const beforeAfter = useBeforeAfter(editor);
  // The Library's page preview: the canvas area's one side pane with the font preview (`0137`).
  const libraryPane = useLibraryPane(preview.store.open);
  const licences = useLicencesPane();
  const toolChange = useToolChangePane(editor.getSession, editor.sync);
  // The CNC 3D preview (`specs/aavx-cnc-3d-preview-panel`): the sixth kind of the one side pane.
  const cnc3d = useCncPanel(editor.getSession);
  // The Machine pane (`specs/3q0n-machine-setup-and-jog`): the seventh kind of the one side pane.
  const machinePane = useMachinePane();
  usePaneExclusion(preview.store.open, beforeAfter.open, preview.close, beforeAfter.close);
  // The library browser (`specs/0152`): the fourth kind of the one side pane.
  const libraryBrowser = useLibraryBrowser();
  useEffect(() => trackBarOpener(), []);
  useEffect(() => registerPaneCloser("before-after", beforeAfter.close), [beforeAfter.close]);
  useEffect(() => {
    if (beforeAfter.open) {
      claimPane("before-after");
    } else {
      releasePane("before-after");
    }
  }, [beforeAfter.open]);
  const { getSession, syncRevision } = editor;
  const placeOn = usePlaceOn(editor);
  const keepViewOrigin = useCallback(
    (delta: number) => getSession()?.keep_view_origin_for_panel_toggle(delta),
    [getSession],
  );
  const returnToText = () => {
    if (editor.text.editing) {
      editor.text.sinkRef.current?.focus({ preventScroll: true });
    } else {
      editor.containerRef.current?.focus();
    }
  };
  // The Glyphs button (`specs/0082-glyph-table` criterion 2): the pane in Glyphs mode, closed by
  // a second press; a mouse press hands the keyboard back, a key goes to the search field.
  const glyphsPressed = preview.store.open && preview.mode === "glyphs";
  const glyphs = {
    shown: editor.text.bar.sampleNode !== "",
    pressed: glyphsPressed,
    onPress: (byKeyboard: boolean) => {
      if (glyphsPressed) {
        preview.close();
      } else {
        preview.setMode("glyphs");
        setPreviewOpen(true, byKeyboard);
      }
      if (!byKeyboard) {
        returnToText();
      }
    },
  };
  // The On path button and groups (`specs/0080-text-on-path`), the same in both bars.
  const textPath = {
    bar: editor.text.bar.path,
    onPress: editor.text.path.pressOnPath,
    onRelease: editor.text.path.release,
  };
  const recoveryRef = useRef<RecoveryApi | null>(null);
  const localJob = useLocalJob();
  const savedRef = useRef<(bytes: Uint8Array, thumbnail: Uint8Array | null) => void>(() => undefined);
  const discardedRef = useRef<() => Promise<void> | void>(() => undefined);
  const project = useProject({
    editor,
    onSaved: (bytes, thumbnail) => savedRef.current(bytes, thumbnail),
    afterDiscard: () => discardedRef.current(),
    localJob,
    panelOpen,
    panel: documentPanel,
    onOpenError: (message: string, title = "Can't open project") => setOpenError({ message, title }),
    onSaveError: setSaveErrorMessage,
    onQuit: () => recoveryRef.current?.end(),
  });
  // The recovery copy of the open project and the offer of the copies a crash left
  // (`specs/0136-autosave-and-restore`).
  const recovery = useRecovery({ editor, project, panelOpen, panel: documentPanel });
  // The pen window's link: its button, the hold around fate dialogs, its Save (`0158` 2a).
  useMainWindowLink(editor, { fateOpen: project.fateOpen, save: project.save });
  useEffect(() => {
    recoveryRef.current = recovery;
  });
  // Ctrl+V and Ctrl+C for images (`specs/0087-image-clipboard-and-drop`).
  useImageClipboard(editor, project.pasteImage, project.pasteFiles);
  const collab = useCollaboration(editor);
  const operations = useOperations(editor);
  // The Select bar's kind buttons, the unfolded row and the Operations view toggle (`specs/0111`).
  const operationTools = useOperationTools(editor);
  // The laser fixtures of the active laser page (`specs/0102-laser-fixtures`).
  const fixtures = useFixtures(editor);
  // The profile records: queued writes, their failure notice, a reload on focus and storage.
  useMachineRecords(editor);
  // The selected fixture: the Select bar shows its Lock alone (criteria 31, 32); not on a read only page.
  const selectedLock = selectedLockBar(fixtures.view);
  // The fixture jobs of the active laser page (`specs/0103-fixture-jobs`).
  const fixtureJobs = useFixtureJobs(editor);
  // Registration marks and the Print and cut group (`specs/0121-print-and-cut`).
  const printAndCut = usePrintAndCut(editor);
  // The Output tab, the Toolpath view toggle and Export job file (`specs/0029`).
  const output = useOutput(
    editor,
    () => project.info.fileName,
    (message, title) => setOpenError({ message, title }),
  );
  // The Machine pane's Jog tab acts on the active laser page: Set origin here, Focus point and the
  // head ring (`specs/3q0n` slice 4). Its pick of a frame shape is the Operations tab's own.
  const jogFrame = useFramePage(
    output.session.get,
    output.session.sync,
    workbenches.list.page.id ?? "",
    output.view?.frame ?? { enabled: false, cause: "Nothing to frame" },
    output.view?.start?.value === "head_position",
  );
  // The Continue job mode ends when another tool is picked (`specs/x0k2-continue-job` ux-notes 1); its bar
  // replaces the Select bar while it is open.
  const continuing = useContinueFlow() !== null;
  const toolWas = useRef(editor.tool);
  useEffect(() => {
    if (toolWas.current !== editor.tool && editor.tool !== "select") continueFlow.end();
    toolWas.current = editor.tool;
  }, [editor.tool]);
  // Opening the flow switches to Select and closes the bars that would sit beside its own; opening
  // one of them (Crop, Recognise, Tiling) while it is open ends it.
  const barOpen = editor.recognise.open || editor.tiling.open || cropBar.view != null;
  const barWas = useRef({ continuing: false, barOpen: false });
  useEffect(() => {
    const was = barWas.current;
    barWas.current = { continuing, barOpen };
    if (continuing && !was.continuing) {
      if (editor.tool !== "select") editor.setTool("select");
      if (editor.recognise.open) editor.recognise.leave();
      if (editor.tiling.open) editor.tiling.cancel();
      if (cropBar.view) cropBar.close();
    } else if (continuing && barOpen && !was.barOpen) {
      continueFlow.end();
    }
  }, [continuing, barOpen]); // eslint-disable-line react-hooks/exhaustive-deps
  const jogPageProfile = output.view?.controls === "full" ? (output.view.send?.profileId ?? null) : null;
  // The Settings block and the Materials section (`specs/0028-material-test-library`).
  const operationSettings = useOperationSettings(editor);
  const materials = useMaterials(editor);
  // The Test grid tool and its bar (`specs/0112`); the bar also edits one selected grid.
  const testGrid = useTestGridTool(editor, editor.tool === "test-grid", editor.containerRef);
  // The Generators tool's bar (`specs/0141-parametric-generators`).
  const generatorKinds = useGeneratorKinds(editor);
  // The QR code tool: the code family's bar (`specs/nnm2-qr-code-tool`).
  const qrCodeTool = useQrCodeTool(editor);
  const boxFromPath = useBoxFromPath(editor);
  // The grid's bar is the Test grid tool's alone; a selected grid shows the Select bar and the
  // Style tab's Test grid block (`specs/0112` revision 2026-12-07, criterion 34).
  const gridBar = testGrid.view !== null && editor.tool === "test-grid";
  // "New material" of the bar and of the block: the Materials tab opens on its form.
  const openMaterialForm = (grid: string) => {
    materials.openForm(grid);
    panelOpen.setOpen(true);
    documentPanel.pressTab("materials");
  };
  // The Test cut bar of a selected test cut on an HPGL plotter page (`specs/0159` UX 21.3).
  const testCutView = useMemo<TestCutView | null>(() => {
    void syncRevision;
    const session = getSession();
    return session ? (JSON.parse(session.test_cut_view_json()) as TestCutView | null) : null;
  }, [getSession, syncRevision]);
  const testCutApi = useMemo<TestCutApi | null>(() => {
    if (!testCutView) return null;
    const op = JSON.stringify(testCutView.id);
    const call = <T,>(f: (s: NonNullable<ReturnType<typeof editor.getSession>>) => T, fallback: T): T => {
      const session = editor.getSession();
      if (!session) return fallback;
      const out = f(session);
      editor.sync();
      return out;
    };
    return {
      edit: (field, text) => call((s) => s.edit_test_cut(op, field, text), ""),
    };
  }, [editor, testCutView]);
  const cutBar = editor.tool === "select" && testCutView !== null && testCutApi !== null;
  // The workspace outlives the File tab: its scan and open document stay while other tabs show.
  const workspace = useWorkspace(editor, project);
  // Its sharing, joining and reconnecting (`specs/0095-workspace` criteria 25 to 33).
  const workspaceSync = useWorkspaceSync(editor, project, collab, workspace);
  // My devices: pairing, the device group and synced workspaces (`specs/0096-own-devices-sync`).
  const devices = useDevices(editor, collab, workspace, workspaceSync);
  // A Save of a workspace document writes its registers into the workspace list in the same step,
  // and this device's summary into the devices list at once (`specs/yccg-cloud` c1, answer A2).
  useEffect(() => {
    discardedRef.current = workspace.reopenDiscarded;
    savedRef.current = (_bytes, thumbnail) => {
      // The thumbnail's sealed blob, the container's own or its 80 x 56 drawing (c2 criterion 46).
      const now = Date.now();
      void blobThumbnail(thumbnail, thumbnail_fits_blob, shrinkThumbnail).then((png) => {
        const session = editor.getSession();
        // The size is the one the save packed, without this device's previews (c1 UX pass 5, N23).
        if (!session || !session.workspace_record_save(now, png ?? undefined)) {
          return;
        }
        devices.cloud.writeSummary(session.workspace_id_hex(), session.workspace_summary_json());
      });
    };
  });
  // Roles, leave, add back and the notices (`specs/0097-membership-lifecycle`).
  const membership = useMembership(editor, project, collab, workspace, workspaceSync, devices);

  const workbench = workbenchEntry<WorkbenchContext, ReactNode>(activeKind(workbenches.list));
  const drawingOverlay = (
    <>
        {/* Contextual tool bar: floats over the canvas, right of the tool
         * rail, so showing/hiding it never resizes the canvas
         * (`docs/design-system.md`, "no layout shift on tool switch"). */}
        <div
          // The bars' live box, for the canvas labels and tags that keep clear of them (0164 F42, F50).
          ref={publishBarBox}
          data-bar-area
          inert={historyPreview.kind === "document" || viewOnly !== null}
          // One anchor for every bar: left, right of the tool rail, so a bar's first control never
          // moves with the selection or the tool (`docs/ui-elements.md` §13, 0164 F43, Proposal).
          className={`pointer-events-none absolute top-3 right-3 left-[calc(var(--rail-right)+12px)] z-20 flex justify-start ${
            historyPreview.kind === "document" || viewOnly !== null ? "opacity-40" : ""
          } ${
            // The Select bar's chips (Curve to Bézier, Width) go to a second row when they do
            // not fit beside it, so they never squeeze it (`specs/0110` UX review U4).
            editor.tool === "select" ? "flex-wrap items-start gap-y-2" : ""
          }`}
        >
          {editor.tool === "generators" ? (
            <GeneratorsBar api={generatorKinds} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {editor.tool === "qr-code" ? (
            <QrCodeBar api={qrCodeTool} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {editor.tool === "select" && editor.recognise.open ? (
            <RecogniseBar recognise={editor.recognise} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {editor.tool === "select" && editor.tiling.open ? <TilingBar tiling={editor.tiling} /> : null}
          {/* A selected fixture, job or set, has the Lock bar (`specs/0113` criteria 31, 32). */}
          {editor.tool === "select" && !gridBar && !continuing && !editor.recognise.open && !editor.tiling.open && selectedLock ? (
            <FixtureLockBar row={selectedLock.row} setName={selectedLock.setName} api={fixtures} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {cropBar.view ? <CropBar api={cropBar} onReturnFocus={() => editor.containerRef.current?.focus()} /> : null}
          <ContinueBar frame={jogFrame} pageProfile={output.view?.send?.profileId ?? null} changeView={workbenches.machines.changeView} measureLegs={workbenches.machines.measureLegs} jogView={workbenches.machines.jogView} onReturnFocus={() => editor.containerRef.current?.focus()} />
          {editor.tool === "select" && !continuing && !editor.simplify.view.open && !editor.smallPaths.view.open && !editor.smartSimplify.view.open && !cropBar.view && !gridBar && !cutBar && !editor.recognise.open && !editor.tiling.open && !fixtures.view?.selected ? (
            <SelectToolbar
              reduce={{ simplifyEnabled: editor.direction.reverseEnabled, simplify: editor.simplify.open, smallPathsEnabled: editor.selectionCount > 0, smallPaths: editor.smallPaths.open, smartEnabled: editor.direction.reverseEnabled, smart: editor.smartSimplify.open, cleanUpShown: editor.cleanUp.shown, cleanUp: editor.cleanUp.press }}
              direction={{
                showing: editor.direction.showing,
                reverseEnabled: editor.direction.reverseEnabled,
                toggle: () => editor.setShowDirection(!editor.direction.showing),
                reverse: editor.reverseDirection,
                onReturnFocus: () => editor.containerRef.current?.focus(),
              }}
              moveOnly={editor.getSession()?.selection_move_only() ?? false}
              scaleStrokeWidth={editor.scaleStrokeWidth}
              onSetScaleStrokeWidth={editor.setScaleStrokeWidth}
              scaleCornerRadius={editor.scaleCornerRadius}
              onSetScaleCornerRadius={editor.setScaleCornerRadius}
              linkCorners={editor.linkCorners}
              onSetLinkCorners={editor.setLinkCorners}
              bar={editor.selectBar}
              onSetRadius={editor.setSelectedRadius}
              onRemoveRounding={editor.removeCornerRounding}
              onSetPointCount={editor.setSelectedPointCount}
              onPreviewRatio={editor.previewSelectedRatio}
              onCommitRatio={editor.commitSelectedRatio}
              onSetRatio={editor.setSelectedRatio}
              onCancelRatio={editor.cancelSelectedRatio}
              onConvertToPaths={editor.text.objectToPath}
              objectToPathNotice={editor.text.objectToPathNotice}
              textBar={editor.text.bar}
              glyphs={glyphs}
              textRow2={textRow2}
              onShowFonts={showFonts}
              onSetTextSize={editor.text.setSize}
              onPreviewTextSize={editor.text.previewSize}
              onPressTextWeight={editor.text.pressWeight}
              onPressTextItalic={editor.text.pressItalic}
              onSetTextAlign={editor.text.setAlign}
              onSetTextWritingMode={editor.text.setWritingMode}
              textPath={textPath}
              onSetTextOrientation={editor.text.setOrientation}
              strokeToPath={{
                shown: editor.flipEnabled && editor.selectBar.strokeToPathShown,
                enabled: editor.selectBar.strokeToPathEnabled,
                onPress: editor.strokeToPath.apply,
                notice: editor.strokeToPath.notice,
              }}
              bridge={{
                shown: railCommands.booleans.bridgeAvailability === "ready",
                ready: railCommands.booleans.bridgeAvailability === "ready" && !railCommands.booleans.busy,
                onBridge: () => railCommands.booleans.apply("bridge"),
              }}
              boxFromPath={{
                shown: editor.flipEnabled && boxFromPath.shown,
                onPress: boxFromPath.apply,
                notice: boxFromPath.notice,
              }}
              linkedCloneShown={editor.clones.shown}
              onLinkedClone={() => editor.clones.apply("linked-clone")}
              linkedCloneNotice={editor.clones.barNotice}
              placeOn={placeOn}
              traceShown={editor.trace.available}
              onTrace={() => editor.setTool("trace")}
              recognise={{
                shown: editor.recognise.available,
                onEnter: editor.recognise.enter,
                notice: editor.recognise.barNotice,
              }}
              flipEnabled={editor.flipEnabled}
              gridCommandsHidden={editor.gridCommandsHidden}
              flip={editor.flip}
              align={editor.align}
              guideState={editor.guideState}
              onToggleGuide={editor.toggleGuide}
              stock={{ state: editor.stockState, onToggle: editor.toggleStock }}
              clip={editor.clip}
              arcBar={editor.arcBar}
              operationKinds={{
                buttons: operations.view?.selectBarKinds ?? null,
                entered: operations.view?.enteredGroup != null,
                onPress: (kind, shift) => operationTools.press(kind, shift),
                onLeaveGroup: operationTools.leaveGroup,
                row2: operations.view?.selectBarKinds?.some((k) => k.kind === "bore") ? millRow2 : kindsRow2,
                tabs:
                  operations.view?.tabsTool == null || operations.view.tabsTool === undefined
                    ? undefined
                    : {
                        on: operations.view.tabsTool,
                        onToggle: (on) => operationTools.setTabsTool(on),
                        onBack: operations.view.tabsBack
                          ? ((back) => () => operationTools.setTabsOwn(back, false))(operations.view.tabsBack)
                          : undefined,
                      },
              }}
              tile={{ slot: editor.tiling.slot, onEnter: editor.tiling.enter, onRelease: editor.tiling.release }}
              widthEdit={<WidthEditToggle editor={editor} inBar />}
              onReturnFocus={() => editor.containerRef.current?.focus()}
            />
          ) : null}
          {editor.tool === "select" && !editor.recognise.open && !editor.tiling.open ? <CurveToBezierButton editor={editor} /> : null}
          {editor.tool !== "node" && editor.tool !== "select" ? <WidthEditToggle editor={editor} /> : null}
          {cutBar && testCutView && testCutApi ? (
            <TestCutBar view={testCutView} api={testCutApi} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {gridBar && testGrid.view ? (
            <TestGridBar
              tool={testGrid}
              view={testGrid.view}
              onNewMaterial={openMaterialForm}
              onReturnFocus={() => editor.containerRef.current?.focus()}
            />
          ) : null}
          {editor.tool === "trace" ? (
            <TraceBar
              trace={editor.trace}
              info={traceInfo}
              onImport={() => project.importFiles()}
              onReturnFocus={() => editor.containerRef.current?.focus()}
            />
          ) : null}
          {editor.tool === "pen" ? <PenModeBar editor={editor} /> : null}
          {editor.tool === "pencil" ? <PencilBar editor={editor} /> : null}
          {editor.tool === "node" && editor.centreLines.open ? (
            <CentreLinesBar api={editor.centreLines} info={centreInfo} onReturnFocus={() => editor.containerRef.current?.focus()} />
          ) : null}
          {(editor.tool === "node" || editor.tool === "select") && editor.simplify.view.open ? (
            <SimplifyBar
              api={editor.simplify}
              barLength={barLength}
              onApplied={(text) => {
                if (text !== null) editor.showHistoryNotice(text, 5000, "canvas", "status");
              }}
              onReturnFocus={() => returnBarFocus(editor.containerRef.current)}
            />
          ) : null}
          {(editor.tool === "node" || editor.tool === "select") && editor.smartSimplify.view.open ? (
            <SmartSimplifyBar
              api={editor.smartSimplify}
              barLength={barLength}
              onApplied={(text) => {
                if (text !== null) editor.showHistoryNotice(text, 5000, "canvas", "status");
              }}
              onReturnFocus={() => returnBarFocus(editor.containerRef.current)}
            />
          ) : null}
          {(editor.tool === "node" || editor.tool === "select") && editor.smallPaths.view.open ? (
            <RemoveSmallPathsBar
              api={editor.smallPaths}
              barLength={barLength}
              onApplied={(text) => {
                if (text !== null) editor.showHistoryNotice(text, 5000, "canvas", "status");
              }}
              onReturnFocus={() => returnBarFocus(editor.containerRef.current)}
            />
          ) : null}
          {editor.tool === "node" && editor.roundCorners.view.open ? (
            <RoundCornersBar
              api={editor.roundCorners}
              barLength={barLength}
              onApplied={(text) => {
                if (text !== null) editor.showHistoryNotice(text, 5000, "canvas", "status");
              }}
              onReturnFocus={() => returnBarFocus(editor.containerRef.current)}
            />
          ) : null}
          {editor.tool === "node" && !editor.centreLines.open && !editor.simplify.view.open && !editor.smallPaths.view.open && !editor.smartSimplify.view.open && !editor.roundCorners.view.open ? (
            <NodeToolbar
              closePath={{
                state: closePathState,
                onClose: editor.closePath,
                onReturnFocus: () => editor.containerRef.current?.focus(),
                tool: editor.tool,
                selectionCount: editor.selectionCount,
              }}
              state={editor.nodeToolbarState}
              position={{ api: editor.nodePosition, onReturnFocus: () => editor.containerRef.current?.focus() }}
              tool={editor.tool}
              selectionCount={editor.selectionCount}
              actions={{
                insertSelected: editor.insertSelected,
                insertNodes: editor.insertNodes,
                divide: editor.divide,
                deleteKeepShape: editor.deleteKeepShape,
                deleteSelected: editor.deleteSelected,
                roundCorners: { enabled: editor.cornerRoundAvailable, open: editor.roundCorners.open },
                convertSelected: editor.convertSelected,
                makeLine: editor.makeLine,
                makeCurve: editor.makeCurve,
                joinSelected: editor.joinSelected,
                splitSelected: editor.splitSelected,
                direction: {
                  showing: editor.direction.showing,
                  reverseEnabled: editor.direction.reverseEnabled,
                  toggle: () => editor.setShowDirection(!editor.direction.showing),
                  reverse: editor.reverseDirection,
                  onReturnFocus: () => editor.containerRef.current?.focus(),
                },
                reduce: {
                  simplifyEnabled: editor.direction.reverseEnabled,
                  simplify: editor.simplify.open,
                  smallPathsEnabled: editor.selectionCount > 0,
                  smallPaths: editor.smallPaths.open,
                  smartEnabled: editor.direction.reverseEnabled,
                  smart: editor.smartSimplify.open,
                  cleanUpShown: editor.cleanUp.shown,
                  cleanUp: editor.cleanUp.press,
                },
              }}
              centreLines={
                editor.selectionCount > 0 ? (
                  <CentreLinesButton
                    enabled={editor.selectBar.centreLinesEnabled}
                    refusal={editor.selectBar.centreLinesEnabled ? "none" : editor.centreLines.refusalKind()}
                    api={editor.centreLines}
                  />
                ) : null
              }
              widthEdit={<WidthEditToggle editor={editor} inBar />}
            />
          ) : null}
          {editor.tool === "text" ? (
            <TextBar
              bar={editor.text.bar}
              onShowFonts={showFonts}
              onSetSize={editor.text.setSize}
              onPreviewSize={editor.text.previewSize}
              editing={editor.text.editing}
              onPressWeight={editor.text.pressWeight}
              onPressItalic={editor.text.pressItalic}
              onSetAlign={editor.text.setAlign}
              onSetWritingMode={editor.text.setWritingMode}
              path={textPath}
              onSetOrientation={editor.text.setOrientation}
              glyphs={glyphs}
              row2={textRow2}
              handwriting={handwriting}
              onReturnFocus={() => {
                if (editor.text.editing) {
                  editor.text.sinkRef.current?.focus({ preventScroll: true });
                } else {
                  editor.containerRef.current?.focus();
                }
              }}
            />
          ) : null}
          {editor.tool === "polygon-star" ? (
            <ShapeToolbar
              tool={editor.tool}
              polyStarMode={editor.polyStarMode}
              polyStarPointCount={editor.polyStarPointCount}
              polyStarRatio={editor.polyStarRatio}
              onSetPolyStarMode={editor.setPolyStarMode}
              onSetPolyStarPointCount={editor.setPolyStarPointCount}
              onSetPolyStarRatio={editor.setPolyStarRatio}
              onReturnFocus={() => editor.containerRef.current?.focus()}
            />
          ) : null}
        </div>
        {/* After the bars in the tab order: canvas, bars, then the indicator's buttons. */}
        <CanvasNotice
          notice={editor.canvasNotice}
          groupDepth={editor.grouping.depth}
          groupClipLevels={editor.clip.clipLevels}
          onLeaveToLevel={(level) => {
            editor.grouping.leaveToLevel(level);
            // The pressed crumb unmounts; keep the keyboard on the canvas.
            editor.containerRef.current?.focus();
          }}
          announcement={editor.grouping.announcement}
          laserGroup={operations.view?.enteredGroup ?? null}
          persistent={
            <>
              <ImportReportNotice />
              <HistoryPreviewLine getSession={editor.getSession} />
              <ViewOnlyLine />
              <SlotReplaceNotice />
            </>
          }
        />
    </>
  );
  const workbenchContext: WorkbenchContext = {
    editor,
    sketch,
    workbenches,
    railCommands,
    paused: historyPreview.kind === "document" || viewOnly !== null,
    onImport: () => void project.importFiles(),
    drawingOverlay,
  };

  return (
    // The one tooltip provider of the app: every `Tooltip` and `SliderTip` below needs it, and a
    // component that renders one without it throws (`frontend/tests/tooltipProvider.test.ts`).
    <TooltipProvider>
    <div className="flex h-screen w-screen flex-col overflow-clip" data-scroll-lock="">
      {/* The one polite line of the block "Differs from machine" (`specs/cac8` UX 8). */}
      <DifferenceStatus />
      <div className="flex min-h-0 flex-1">
        {/* The canvas area: the drawing, and the font preview beside it or over it
         * (`specs/0077-font-preview`). */}
        <CanvasArea
          keepViewOrigin={keepViewOrigin}
          coverDrawing={editor.coverCanvasRight}
          open={preview.store.open || beforeAfter.open || libraryPane.open || libraryBrowser.open || licences.open || cnc3d.open || toolChange.open || machinePane.open}
          minimums={machinePane.open ? MACHINE_PANE_MINIMUMS : cnc3d.open ? CNC_PANE_MINIMUMS : undefined}
          wantFull={
            machinePane.open
              ? machinePane.full
              : cnc3d.open
              ? cnc3d.full
              : toolChange.open
              ? toolChange.full
              : licences.open
              ? licences.full
              : beforeAfter.open
              ? beforeAfter.full
              : libraryPane.open
                ? libraryPane.full
                : libraryBrowser.open
                  ? libraryBrowser.wantFull
                  : preview.wantFull
          }
          size={
            beforeAfter.open || libraryPane.open || licences.open || toolChange.open || machinePane.open
              ? SIZE_RANGE.min
              : libraryBrowser.open
                ? paneLayoutSize(libraryBrowser.prefs.size)
                : preview.size
          }
          toggleFull={
            machinePane.open
              ? machinePane.toggleFull
              : cnc3d.open
              ? cnc3d.toggleFull
              : toolChange.open
              ? toolChange.toggleFull
              : licences.open
              ? licences.toggleFull
              : beforeAfter.open
              ? beforeAfter.toggleFull
              : libraryPane.open
                ? libraryPane.toggleFull
                : libraryBrowser.open
                  ? libraryBrowser.toggleFull
                  : preview.toggleFull
          }
          split={
            machinePane.open
              ? machinePane.split
              : cnc3d.open
              ? cnc3d.split
              : toolChange.open
              ? toolChange.split
              : licences.open
              ? licences.split
              : beforeAfter.open
              ? beforeAfter.split
              : libraryPane.open
                ? libraryPane.split
                : libraryBrowser.open
                  ? libraryBrowser.split
                  : preview.split
          }
          setSplit={
            machinePane.open
              ? machinePane.setSplit
              : cnc3d.open
              ? cnc3d.setSplit
              : toolChange.open
              ? toolChange.setSplit
              : licences.open
              ? licences.setSplit
              : beforeAfter.open
              ? beforeAfter.setSplit
              : libraryPane.open
                ? libraryPane.setSplit
                : libraryBrowser.open
                  ? libraryBrowser.setSplit
                  : preview.setSplit
          }
          dividerLabel={
            machinePane.open
              ? "Machine settings width"
              : cnc3d.open
              ? "3D preview width"
              : toolChange.open
              ? "Tool change view width"
              : licences.open
              ? "Licences width"
              : beforeAfter.open
              ? undefined
              : libraryPane.open
                ? "Page preview width"
                : libraryBrowser.open
                  ? "Resize library browser"
                  : undefined
          }
          pane={(layout, switchView, resizing) => (
            // The one place the side panes mount: a render error in one leaves the app usable. The
            // Machine pane has its own, inside its frame.
            <ErrorBoundary
              key={machinePane.open ? "machine" : cnc3d.open ? "cnc" : toolChange.open ? "tool-change" : licences.open ? "licences" : beforeAfter.open ? "before-after" : libraryPane.open ? "library-pane" : libraryBrowser.open ? "library" : "fonts"}
              where="Side pane"
              fallback={(error, reset) => <PaneFailure error={error} onRetry={reset} />}
            >
              {machinePane.open ? (
            <MachinePane
              api={machinePane}
              workbenches={workbenches}
              layout={layout}
              frame={jogFrame}
              pageProfileId={jogPageProfile}
              onSwitchView={switchView}
              onReturnFocus={returnToText}
            />
          ) : cnc3d.open ? (
            <CncPreviewPane api={cnc3d} layout={layout} onSwitchView={switchView} onReturnFocus={returnToText} />
          ) : toolChange.open ? (
            <ToolChangePane view={toolChange.view} playing={toolChange.playing} onRaise={toolChange.raise} layout={layout} onSwitchView={switchView} onReturnFocus={returnToText} />
          ) : licences.open ? (
            <LicencesPane layout={layout} onSwitchView={switchView} onReturnFocus={returnToText} />
          ) : beforeAfter.open ? (
            <BeforeAfterPane api={beforeAfter} layout={layout} onSwitchView={switchView} onReturnFocus={returnToText} />
          ) : libraryPane.open ? (
            <LibraryPreview
              getSession={editor.getSession}
              sync={editor.sync}
              canvasRef={editor.canvasRef}
              showNotice={editor.showHistoryNotice}
              activeIsSketch={() => sketch.view.workbench === "sketch"}
              layout={layout}
              onSwitchView={switchView}
            />
          ) : libraryBrowser.open ? (
            <LibraryBrowser
              api={libraryBrowser}
              layout={layout}
              onSwitchView={switchView}
              getSession={editor.getSession}
              sync={editor.sync}
              showNotice={editor.showHistoryNotice}
              canvasRef={editor.canvasRef}
              onReturnFocus={returnToText}
            />
          ) : (
            <FontPreview
              preview={preview}
              layout={layout}
              resizing={resizing}
              onSwitchView={switchView}
              currentFace={editor.text.fonts.current?.index ?? null}
              onPick={editor.text.pickFamily}
              tileFace={editor.text.tileFace}
              onReturnFocus={returnToText}
              glyphSubject={editor.text.glyphSubject}
              onInsertGlyph={editor.text.insertGlyph}
            />
          )}
            </ErrorBoundary>
          )}
          drawing={
            <>
        {/* The canvas region, a grid of the rulers' corner square, the two
         * ruler strips and the viewport (`specs/0015-document-size-and-rulers`):
         * the rulers shrink the viewport and are not drawn over it. */}
        <div
          className="grid min-h-0 min-w-0 flex-1"
          style={{
            gridTemplateColumns: `${RULER_THICKNESS_PX}px minmax(0, 1fr)`,
            gridTemplateRows: `${RULER_THICKNESS_PX}px minmax(0, 1fr)`,
          }}
        >
        <Rulers editor={editor} unit={documentPanel.view.unit} />
        {/* The viewport: the rail and the bars' overlay row are anchored to
         * it, not to the window, so no bar is ever drawn under the
         * properties panel on its right (`0007` criterion 39) or over a
         * ruler. */}
        <div className="relative flex min-h-0 min-w-0">
        {workbench?.rail(workbenchContext)}
        <Canvas
          overOperationRow={operations.dropKey !== null}
          fitCue={fixtures.fitCue}
          editor={editor}
          gradient={gradient}
          sketch={sketch}
          onDropFiles={project.importFiles}
          overlay={
            <>
              <PresenceOverlay getSession={editor.getSession} />
              <PenViewFrame getSession={editor.getSession} />
              <CropOverlay api={cropBar} />
            </>
          }
          showPageFrames
          onToggleOperationsView={operationTools.toggleView}
          onToggleToolpathView={output.toggleRoute}
          pageLabels={{
            profilesOf: (kind) => workbenches.familyProfiles[kind] ?? workbenches.profiles,
            // The page becomes active, then takes the machine: one history step "Pick profile".
            pickMachine: (page, profile) => {
              documentPanel.pageAction("activate", page);
              workbenches.output.pick(profile);
            },
            rename: (page, name) => documentPanel.pageAction("rename", page, name),
            remove: (page) => {
              const session = editor.getSession();
              const count = () => (session ? readPages(session.pages_json()).length : 0);
              const before = count();
              documentPanel.pageAction("delete", page);
              return count() < before;
            },
          }}
          addPage={{
            onShowSlot: (room) => {
              // The slot stays clear of the tool rail and the floating top toolbar (64 px from the canvas top).
              editor.getSession()?.show_add_page_slot(room.width, room.height, RAIL_FREE_LEFT_PX, 64);
              editor.sync();
            },
            kinds: kindOptions(workbenches.list),
            profilesOf: (kind) => ownMachines(workbenches.machines.view?.sections, kind),
            onAdd: (kind, profile) => {
              if (workbenches.addPage(kind, profile)) {
                // Focus lands on the new page's row when the page list is on screen.
                requestAnimationFrame(() => {
                  const rows = document.querySelectorAll<HTMLElement>("[data-page-name]");
                  rows[rows.length - 1]?.focus();
                });
              }
            },
          }}
        />
        <CollaborationPill
          view={collab.view}
          onOpen={() => {
            panelOpen.setOpen(true);
            documentPanel.pressTab("share");
          }}
        />
        <HistoryPreviewFrame />
        {workbench?.overlay?.(workbenchContext)}
        </div>
        </div>
            </>
          }
        />
        <PropertiesPanel
          recovery={recovery}
          sketch={sketch}
          workbenches={workbenches}
          editor={editor}
          gradient={gradient}
          adjust={adjust}
          onToggleBeforeAfter={() => void beforeAfter.toggle()}
          document={documentPanel}
          panelOpen={panelOpen}
          project={project}
          traceInfo={cncInfo.available ? cncInfo : centreInfo.available ? centreInfo : traceInfo}
          collab={collab}
          workspace={workspace}
          workspaceSync={workspaceSync}
          devices={devices}
          membership={membership}
          operations={operations}
          fixtures={fixtures}
          fixtureJobs={fixtureJobs}
          printAndCut={printAndCut}
          operationSettings={operationSettings}
          operationTools={operationTools}
          materials={materials}
          output={output}
          testGrid={testGrid}
          onNewMaterial={openMaterialForm}
        />
      </div>
      <PenProbe />
      <ErrorDialog
        title={openError?.title ?? "Can't open project"}
        message={openError?.message ?? null}
        onDismiss={() => setOpenError(null)}
      />
      <ErrorDialog
        title="Can't save project"
        message={saveErrorMessage}
        onDismiss={() => setSaveErrorMessage(null)}
      />
    </div>
    </TooltipProvider>
  );
}

export default App;
