import { PanelTooltipScope } from "@/components/ui/tooltip";
import { useViewOnly } from "@/lib/viewOnlyStore";
import { useFramePage } from "@/hooks/useFramePage";
import { Frame, Plus, TriangleAlert } from "lucide-react";
import { GLYPH } from "@/components/ui/looks";
import { selectedRow } from "@/lib/fixturesView";
import { FixturesTab } from "@/components/workbench/FixturesTab";
import { CncToolsTab } from "@/components/workbench/CncToolsTab";
import { CutterMaterialsTab } from "@/components/panel/CutterMaterialsTab";
import { FabricsTab } from "@/components/panel/FabricsTab";
import { MachinesTab } from "@/components/workbench/MachinesTab";
import { ManifestTab } from "@/components/workbench/ManifestTab";
import { MachineControls } from "@/components/panel/MachineControls";
import { OperationsSection } from "@/components/panel/OperationsSection";
import { OutputGroup } from "@/components/panel/OutputGroup";
import type { OutputApi } from "@/hooks/useOutput";
import { FixtureJobsSection } from "@/components/panel/FixtureJobsSection";
import type { FixtureJobsApi } from "@/hooks/useFixtureJobs";
import { MaterialsTab } from "@/components/panel/MaterialsTab";
import type { MaterialsApi } from "@/hooks/useMaterials";
import type { OperationSettingsApi } from "@/hooks/useOperationSettings";
import type { OperationToolsApi } from "@/hooks/useOperationTools";
import type { FixturesApi } from "@/hooks/useFixtures";
import type { OperationsApi } from "@/hooks/useOperations";
import { ExtensionsGroup } from "@/components/panel/ExtensionsGroup";
import { PreferencesGroup } from "@/components/panel/PreferencesGroup";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { useMachinesDue } from "@/hooks/useServiceView";
import { contributionOf } from "@/workbenches/registry";
import { KindChip } from "@/components/KindChip";
import { SketchParameters } from "@/components/sketch/SketchParameters";
import type { SketchApi } from "@/hooks/useSketch";
import { SketchesPanel } from "@/components/sketch/SketchesPanel";
import { panelHandlesEscape } from "@/lib/panelEscape";
import { FontsTab } from "@/components/panel/FontsTab";
import { LibraryTab } from "@/components/panel/LibraryTab";
import { CameFromBlock } from "@/components/panel/CameFromBlock";
import { LibraryOpenSource } from "@/components/LibraryPreview";
import { useTextLayout } from "@/hooks/useTextLayout";
import { focusCurrentFont, fontsSubject } from "@/lib/textText";
import { useCallback, useEffect, useId, useRef, useState } from "react";

import { PrintAndCutSection } from "@/components/panel/PrintAndCutSection";
import { RegistrationMarksBlock } from "@/components/panel/RegistrationMarksBlock";
import type { PrintAndCutApi } from "@/hooks/usePrintAndCut";
import { DocumentSection } from "@/components/panel/DocumentSection";
import { CreditsBlock } from "@/components/panel/CreditsBlock";
import { PenDisplaySection } from "@/components/PenProbe";
import { ExportSvgSection } from "@/components/panel/ExportSvgSection";
import { FileTab } from "@/components/panel/FileTab";
import { RecentDocuments } from "@/components/panel/RecentDocuments";
import { useRecentDocuments } from "@/hooks/useRecentDocuments";
import { CloudRecent } from "@/components/panel/CloudRecent";
import { CloudSection } from "@/components/panel/CloudSection";
import { WorkspaceSection } from "@/components/panel/WorkspaceSection";
import { HistoryTab } from "@/components/panel/HistoryTab";
import { LayersTab } from "@/components/panel/LayersTab";
import { PanelStrip } from "@/components/panel/PanelStrip";
import { GridSection } from "@/components/panel/GridSection";
import { SnappingSection } from "@/components/panel/SnappingSection";
import { CloneBlock } from "@/components/panel/CloneBlock";
import { GeneratorBlock } from "@/components/panel/GeneratorBlock";
import { TestGridBlock } from "@/components/panel/TestGridBlock";
import type { TestGridToolApi } from "@/hooks/useTestGridTool";
import { StyleSection } from "@/components/panel/StyleSection";
import { StockStyleBlock } from "@/components/panel/StockStyleBlock";
import { useGeneratorBlock } from "@/hooks/useGenerators";
import { useGeneratorPresets } from "@/hooks/useGeneratorPresets";
import { useSketchInstance } from "@/hooks/useSketchInstance";
import { TraceInfoPage } from "@/components/panel/TraceInfoPage";
import { AccountStatus } from "@/components/panel/AccountBlock";
import { useStartHere } from "@/hooks/useStartHere";
import { useStartOver } from "@/hooks/useStartOver";
import type { FoundingAct } from "@/lib/freshActs";
import { ShareTab } from "@/components/panel/ShareTab";
import { useAccount } from "@/hooks/useAccount";
import { quietWhileUnknown } from "@/lib/sessionRecheck";
import { useDesktopAccount } from "@/hooks/useDesktopAccount";
import { useLinkAccount } from "@/hooks/useLinkAccount";
import type { MembershipApi } from "@/hooks/useMembership";
import type { CollaborationApi } from "@/hooks/useCollaboration";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import { Tooltip } from "@/components/ui/tooltip";
import type { DocumentPanelApi } from "@/hooks/useDocumentPanel";
import type { EditorSession } from "@/hooks/useEditorSession";
import type { PanelOpenApi } from "@/hooks/usePanelOpen";
import type { ProjectApi } from "@/hooks/useProject";
import type { RecoveryApi } from "@/hooks/useRecovery";
import type { WorkspaceApi } from "@/hooks/useWorkspace";
import type { WorkspaceSyncApi } from "@/hooks/useWorkspaceSync";
import { useMakeWorkspace } from "@/hooks/useMakeWorkspace";
import type { DevicesApi } from "@/hooks/useDevices";
import { focusSelectedRow, rowToFocus } from "@/lib/focusRow";
import { clearCanvasWish, wantCanvasAfterOpen } from "@/lib/openFocus";
import { roomMembership, syncedHeader } from "@/lib/devicesApi";
import { cloudHeaderWords, viewIsOpens } from "@/lib/workspaceHeaderWords";
import type { TraceInfoApi } from "@/hooks/useTraceInfo";
import { CentreInfoPage } from "@/components/panel/CentreInfoPage";
import { CncInfoPage } from "@/components/panel/CncInfo";
import { CncInfoContext, cncInfoHasOrigin, forgetCncInfo, rememberCncInfo } from "@/lib/cncInfoRequest";
import { CNC_INFO_TAB, CNC_INFO_TITLE } from "@/lib/cncMaterialsText";
import { CENTRE_INFO_TAB, CENTRE_INFO_TITLE } from "@/lib/centreLinesText";
import { useBackgroundPanel } from "@/hooks/useBackgroundPanel";
import { useFormats } from "@/hooks/useFormats";
import { useHistoryScope } from "@/hooks/useHistoryScope";
import { useGrid } from "@/hooks/useGrid";
import { useSnapping } from "@/hooks/useSnapping";
import type { AdjustmentsApi } from "@/hooks/useAdjustments";
import type { GradientApi } from "@/hooks/useGradient";
import { ColourBlocksContext, useColourBlocks } from "@/hooks/useColourBlocks";
import { useStylePanel } from "@/hooks/useStylePanel";
import { appVersion, fileCommandTooltip } from "@/lib/editorSession";
import { TRACE_INFO_TITLE } from "@/lib/traceText";
import { downloadCopy, isTauri, PLATFORM } from "@/platform/host";
import { downloadCopyOffered, focusAfterOpen } from "@/lib/cloudList";
import { projectName } from "@/lib/projectText";
import { type CloudSectionView, useCloudList } from "@/hooks/useCloudList";
import { useConnectors } from "@/hooks/useConnectors";
import { enrolBind } from "@/lib/cloudConnectors";
import { useEnrol } from "@/hooks/useEnrol";
import { type CloudRecentDeps, cloudRecentView } from "@/hooks/cloudRecentView";
import { useRecentThumbnails } from "@/hooks/useRecentThumbnails";
import { useCloudOpen } from "@/hooks/useCloudOpen";
import { useCloudThumbnails } from "@/hooks/useCloudThumbnails";
import { useKeepOnDevice } from "@/hooks/useKeepOnDevice";
import { useListFetch } from "@/hooks/useListFetch";
import { cloud_recent_section_name, devices_browser_text } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { useNewWorkspace } from "@/hooks/useNewWorkspace";
import { useSaveToCloud } from "@/hooks/useSaveToCloud";
import { Button } from "@/components/ui/button";
import { PicturesContext } from "@/lib/picturesContext";
import { openRowOpens } from "@/lib/workspaceSwitch";

interface PropertiesPanelProps {
  sketch: SketchApi;
  /** The workbench registry: the switcher row, a manufacturing's tab and the Extensions group. */
  workbenches: WorkbenchesApi;
  editor: EditorSession;
  /** The gradient fill: the Gradient block in the Style tab (`specs/0124-gradient-fill`). */
  gradient: GradientApi;
  /** The Adjustments group of a selected picture in the Style tab (`specs/0135-image-optimisation`). */
  adjust: AdjustmentsApi;
  /** The Before and after pane's switch, the group's header button. */
  onToggleBeforeAfter: () => void;
  document: DocumentPanelApi;
  /** Whether the body is shown; owned by the app so a request from outside the panel can show it. */
  panelOpen: PanelOpenApi;
  /** The open project: the File tab shows it and the strip carries its dirty dot. */
  project: ProjectApi;
  /** The recovery copies a crash left and the failed-write line (`specs/0136`). */
  recovery: RecoveryApi;
  /** The open workspace (`specs/0095-workspace`): the File tab's Workspace section, desktop only. */
  workspace: WorkspaceApi;
  /** The workspace's sharing in the Share tab (`specs/0095-workspace` criteria 25 to 28). */
  workspaceSync: WorkspaceSyncApi;
  /** My devices (`specs/0096-own-devices-sync`). */
  devices: DevicesApi;
  /** The Trace tool's About Trace tab, last in the strip while the tool is active. */
  traceInfo: TraceInfoApi;
  /** Cooperative editing: the Share tab (`specs/0092-cooperative-editing`). */
  collab: CollaborationApi;
  /** Roles, leave, add back and the notices (`specs/0097-membership-lifecycle`). */
  membership: MembershipApi;
  /** The laser operations of the active laser page (`specs/0101-laser-operations`). */
  operations: OperationsApi;
  /** The laser fixtures of the active laser page (`specs/0102-laser-fixtures`). */
  fixtures: FixturesApi;
  /** The fixture jobs of the active laser page (`specs/0103-fixture-jobs`). */
  fixtureJobs: FixtureJobsApi;
  /** Registration marks and the Print and cut group (`specs/0121-print-and-cut`). */
  printAndCut: PrintAndCutApi;
  /** The Settings block of the selected operations (`specs/0028-material-test-library`). */
  operationSettings: OperationSettingsApi;
  /** The operation tools: the fold of a row, its options and the kind press status (`specs/0111`). */
  operationTools: OperationToolsApi;
  /** The Materials section (`specs/0028-material-test-library`). */
  materials: MaterialsApi;
  /** The Output tab of the active laser page (`specs/0029-laser-job-preview-and-output`). */
  output: OutputApi;
  /** The Test grid tool's API: the bar's fields and the Test grid block read and write through it. */
  testGrid: TestGridToolApi;
  /** "New material" of the Test grid block: the Materials tab opens on its form. */
  onNewMaterial: (grid: string) => void;
}

/**
 * The right-docked properties panel (`specs/0007-stroke-and-fill-styling` criteria 38, 39;
 * `specs/0051-sidebar-and-no-menu/` criteria 1 to 14): a 32 px strip of icon tabs on the edge next
 * to the canvas and, to its right, the 290 px body, full height down to the status bar, a sibling of
 * the canvas region and never an overlay. The collapse control in the strip hides the body; the
 * strip stays. A hidden body is out of the tab order and the canvas region takes its width; the
 * document does not move on screen because the resize keeps the view's top-left origin.
 * `Shift+Ctrl+F` (Style, or Document with nothing selected), `Shift+Ctrl+D` (Document) and
 * `Shift+Ctrl+H` (History) and `Shift+Ctrl+L` (Layers) show the body, choose the tab and move focus to its first control; they
 * never hide it and are ignored during a canvas drag.
 *
 * The header row (the active tab's name and the subject line) does not scroll; the body below it
 * does (`specs/0043-properties-tabs/` criteria 18, 19). Which tab is active, and when it switches,
 * is the session's rule.
 */
export function PropertiesPanel({
  sketch,
  workbenches,
  editor,
  gradient,
  adjust,
  onToggleBeforeAfter,
  document: doc,
  panelOpen,
  project,
  recovery,
  workspace,
  workspaceSync,
  devices,
  traceInfo,
  collab,
  membership,
  operations,
  fixtures,
  fixtureJobs,
  printAndCut,
  operationSettings,
  operationTools,
  materials,
  output,
  testGrid,
  onNewMaterial,
}: PropertiesPanelProps) {
  const { open, setOpen } = panelOpen;
  // The Account block's state (`specs/yccg-cloud` b1): a return from the provider opens the Share
  // tab; the call is repeated each render until the tab is shown. Press only a tab not yet active
  // (pressing the active one would fold the panel).
  const shareTab = doc.view.content === "share";
  const revealShare = useCallback(() => {
    if (!open) {
      setOpen(true);
    }
    if (!shareTab) {
      doc.pressTab("share");
    }
    return open && shareTab;
  }, [open, setOpen, shareTab, doc]);
  // A browser on a cloud's own origin asks that origin; the desktop asks its Server row's cloud
  // through the host (`specs/yccg-cloud` b3). The other of the two is inert.
  // The act whose founding of a new browser group runs: its `Link` answer is no press of the row.
  const founding = useRef<FoundingAct | null>(null);
  const browserAccount = useAccount(collab.cloud, project.replaceThen, revealShare);
  const desktopAccount = useDesktopAccount(isTauri ? collab.server : "", {
    reach: collab.reach,
    refused: devices.view?.access?.kind === "login-required",
  });
  const account = isTauri ? desktopAccount : browserAccount;
  // Link to my account in the Account block (`specs/yccg-cloud` b2): the group's answer is the
  // devices hook's, the cascade reaches every room session.
  const link = useLinkAccount(account, devices, editor.getSession, founding);
  // Start over with an empty cloud space and Delete old cloud space (`specs/yccg-cloud` b4b).
  const startOver = useStartOver(account, isTauri ? undefined : devices, project.replaceThen, revealShare, founding);
  // Start in this browser, for an account without devices (`specs/yccg-cloud` c1b).
  const startHere = useStartHere({
    account,
    devices: isTauri ? undefined : devices,
    link,
    replaceThen: project.replaceThen,
    reveal: revealShare,
    founding,
  });
  const viewOnly = useViewOnly();
  /** The "Fixture jobs" check: each press expands that section and focuses its pick (`specs/0029` P15). */
  const [fixturePickRequest, setFixturePickRequest] = useState(0);
  // The Library tab's document count for the header's subject line (`specs/0137` UX notes 3).
  const [librarySubject, setLibrarySubject] = useState("");
  // The Share tab mark clears once its body was shown for 1 s, never by hovering (0097 2.1).
  const shareShown = open && doc.view.content === "share";
  const { unread, markRead } = membership;
  useEffect(() => {
    if (!shareShown || !unread) {
      return undefined;
    }
    const timer = window.setTimeout(markRead, 1000);
    return () => window.clearTimeout(timer);
  }, [shareShown, unread, markRead]);
  // The removed-device alert shows in My devices and in the File tab's Workspace section; one OK
  // dismisses both, and the workspace's own removed block with them (0096 ux-notes 7.2).
  const devicesForTabs: DevicesApi = {
    ...devices,
    // The desktop's session is not known yet: the group's sign-in alert waits for it.
    view:
      devices.view && account.sessionUnknown
        ? { ...devices.view, access: quietWhileUnknown(devices.view.access, true) }
        : devices.view,
    signInAgain: account.signInAgain,
    dismissRemoved: () => {
      devices.dismissRemoved();
      workspace.dismissRemoved();
    },
  };
  const makeWorkspace = useMakeWorkspace(project, workspace);
  const recentDocuments = useRecentDocuments(`${doc.view.content === "file"}|${project.info.path ?? ""}`);
  const panelId = useId();
  const asideRef = useRef<HTMLElement>(null);
  /** A shortcut asked for the first control: it is focused once the chosen
   * tab's body has rendered (and the panel has opened). */
  const focusAfterShortcut = useRef(false);
  const panel = useStylePanel(editor);
  const colourBlocks = useColourBlocks(editor, panel.view, panel);
  const generators = useGeneratorBlock(editor);
  const generatorPresets = useGeneratorPresets(editor);
  const sketchInstance = useSketchInstance(editor);
  // Placing a generated object shows the Style tab, and the panel body if it was hidden, even from
  // History, Layers or File (`specs/0141` UX notes §2, a stated exception to "they never switch by
  // themselves").
  const placedFrom = useRef(editor.tool);
  const placedPending = useRef(false);
  const { pressTab } = doc;
  // Arming a segment shows the Style tab with the pending block, and a placement while armed shows
  // the placed object there, from every tab (`specs/0151` UX notes §1.1 and §3.2).
  const wasPending = useRef(false);
  useEffect(() => {
    const pending = generators.view?.pending === true;
    const placedWhileArmed =
      wasPending.current && !pending && generators.view !== null && (editor.tool === "generators" || editor.tool === "qr-code");
    if ((pending && !wasPending.current) || placedWhileArmed) {
      setOpen(true);
      pressTab("style");
    }
    wasPending.current = pending;
  }, [editor.tool, generators.view, pressTab, setOpen]);
  useEffect(() => {
    if ((placedFrom.current === "generators" || placedFrom.current === "qr-code") && editor.tool === "select") {
      placedPending.current = true;
    }
    placedFrom.current = editor.tool;
    if (placedPending.current && generators.view) {
      placedPending.current = false;
      setOpen(true);
      pressTab("style");
    }
  }, [editor.tool, generators.view, pressTab, setOpen]);
  const background = useBackgroundPanel(editor);
  const textLayout = useTextLayout(editor.getSession, editor.sync, editor.syncRevision);
  const { getSession } = editor;
  // "On Drawing 2. Double-click to edit." while the selection is move-only (`specs/0106`).
  // `syncRevision` re-renders the panel after every session change.
  const outOfContext = getSession()?.out_of_context_line() ?? "";
  const placedPage = getSession()?.placed_page_block() ?? "";
  const formats = useFormats(getSession, doc);
  const snapping = useSnapping({ getSession, syncRevision: editor.syncRevision, sync:editor.sync });
  const grid = useGrid({ getSession, syncRevision: editor.syncRevision, sync: editor.sync });
  const { shortcut } = doc;
  // In text edit mode the keyboard goes back to the text being edited, so typing goes on after a
  // click on a control (customer 2026-10-26), as after the Text bar's controls.
  const returnFocus = () => {
    if (sketch.view.workbench === "vector" && editor.text.editing) {
      editor.text.sinkRef.current?.focus({ preventScroll: true });
    } else {
      editor.containerRef.current?.focus();
    }
  };
  /** The keyboard goes to the control `selector` names (the File tab's own controls). */
  const focusMarked = (selector: string) => {
    requestAnimationFrame(() => document.querySelector<HTMLElement>(selector)?.focus({ focusVisible: true } as FocusOptions));
  };
  /** The keyboard goes to the tree row of the open document (ux-notes 18.4, 18.6): the selected
   * row, waited for until the tree draws it, else the tree's Tab stop (c1 UX pass 2, finding 11). */
  const focusOpenRow = () => {
    const rows = () => Array.from(document.querySelectorAll<HTMLElement>('section[aria-label="Workspace"] [role="row"]'));
    const focus = (row: HTMLElement | undefined) => row?.focus({ focusVisible: true } as FocusOptions);
    focusSelectedRow(
      () => {
        const row = rows().find((r) => r.getAttribute("aria-selected") === "true");
        return row ? () => focus(row) : null;
      },
      () => {
        const all = rows();
        focus(all[rowToFocus(all.map((r) => ({ selected: false, tabStop: r.tabIndex === 0 })))]);
      },
      (step) => requestAnimationFrame(step),
    );
  };
  // The File tab's cloud sections (`specs/yccg-cloud` c1): their state lives here so that a tab
  // change does not end a New workspace that is making.
  const inWorkspaceDocument = workspace.open && workspace.openPath !== null;
  const signedIn = (account.view as { me?: { signedIn?: boolean } } | null | undefined)?.me?.signedIn === true;
  // A browser opens cloud documents and lists on demand (`specs/yccg-cloud` c2, 20.2 to 20.4).
  const cloudOpen = useCloudOpen({ getSession, workspace, dirty: () => project.dirty, focusCanvas: () => returnFocus() });
  // Its thumbnails on the document rows, fetched with the list (c2 stage 4, Frage 1hhm B).
  const cloudThumbnails = useCloudThumbnails({ enabled: !isTauri, getSession, workspace: workspace.openId, rows: workspace.view.rows });
  const listFetch = useListFetch({
    server: () => devices.cloud.server,
    label: () => collab.name,
    online: () => devices.cloud.group()?.is_online() ?? false,
    adopted: (id) => devices.cloud.adopted(id),
    open: (id, path) => {
      cloudOpen.openNewest(id, path);
      if (path) {
        // A Recent press: the workspace opens with no document and receives that one (21.3).
        void workspace.openStored(id, []);
      } else {
        workspace.openById(id);
      }
    },
  });
  const keep = useKeepOnDevice({
    getSession,
    openId: workspace.openId,
    synced: collab.view.workspace !== null && collab.view.workspace !== undefined,
    otherTab: devices.tabReason !== "" ? devices_browser_text("other-tab") : "",
  });
  // The enrolled connectors live with the panel, not the Machines tab: the Operations footer's
  // machine controls route through them on every tab (`specs/yccg-cloud` D3.2).
  const connectorAddresses = new Map(
    (workbenches.machines.view?.sections ?? []).flatMap((s) => s.rows.map((r) => [r.id, r.connection?.connector_address.trim() ?? ""] as const)),
  );
  const connectors = useConnectors(devicesForTabs.cloud, (id) => connectorAddresses.get(id) ?? "");
  // An enrolment opened from a machine's Connector pick binds that machine (ux-notes 22.5).
  const enrol = useEnrol(devicesForTabs.cloud, (room) => enrolBind.done(room));
  const cloudList = useCloudList({ devices: devicesForTabs, workspace, collab, projectInWorkspace: inWorkspaceDocument, signedIn, startFirst: startHere.first, listFetch, openSession: getSession });
  /** A press on workspace row `id` of `section` (also Recent's "gone" press, ux-notes 21.3). */
  const openCloudRow = (section: CloudSectionView, id: string, open: boolean, keyboard: boolean) => {
    // A press on the open workspace's row moves the focus into its tree, or
    // opens its most recent document when none is open (N48); any other opens the
    // workspace from its local copy (the browser's storage, the synced folder),
    // behind the unsaved-changes check. While a switch runs, the row still shown
    // as open is on its way out: its press is the way back and waits its turn.
    if (open && !workspace.switcher.switching) {
      const newest = openRowOpens(workspace.openPath, workspace.scanned());
      if (newest === null) {
        focusOpenRow();
      } else {
        workspace.openAt(newest, focusOpenRow);
      }
      return;
    }
    const pressed = section.rows.find((row) => row.id === id);
    if (!isTauri && pressed && !pressed.listHere && pressed.place !== "device-only") {
      // Its list is not in this browser: it is fetched first (20.2).
      listFetch.fetch(id, pressed.name);
      return;
    }
    const folder = isTauri ? devices.cloud.folderOf(id) : id;
    if (folder !== "") {
      if (focusAfterOpen(keyboard) === "canvas") {
        wantCanvasAfterOpen(Date.now());
      } else {
        clearCanvasWish();
      }
      // A mouse press ends on the canvas, a key press on the tree (18.3); the
      // tree's own first focus runs a frame after the open, so this waits two.
        workspace.openById(
        folder,
        () => {
          if (focusAfterOpen(keyboard) === "canvas") {
            requestAnimationFrame(() => requestAnimationFrame(returnFocus));
          }
        },
        // The desktop's folder opens once the workspace arrived (N39).
        isTauri ? id : undefined,
      );
    }
  };
  // A cloud section's Recent (`specs/yccg-cloud` c3).
  const recentThumbnails = useRecentThumbnails(
    !isTauri,
    cloudList.sections.flatMap((section) => section.recent.map((row) => row.workspace)),
  );
  const recentDeps: CloudRecentDeps = {
    cloud: devices.cloud,
    workspace,
    cloudOpen,
    listFetch,
    cloudThumbnails,
    recentThumbnails,
    openId: isTauri ? (collab.view.workspace && !collab.view.workspace.joining ? collab.view.workspace.id : "") : workspace.openId,
    reachable: (devicesForTabs.view?.stateWord ?? "") === "",
    otherTab: devices.tabReason !== "" ? devices_browser_text("other-tab") : "",
    openRow: openCloudRow,
    focusOpenRow,
    returnFocus,
  };
  const newWorkspace = useNewWorkspace({
    cloud: devices.cloud,
    taken: () => cloudList.taken(devices.cloud.server),
    project,
    workspace,
    otherTab: devices.tabReason !== "",
    signedIn,
    startFirst: startHere.first,
    showRecoveryCode: () => {
      revealShare();
      devices.recovery.open();
    },
    recoveryReason: devices.recovery.reason,
    room: devices.view?.room ?? "",
    returnFocus,
    focusOpenRow,
    focusHeading: () => focusMarked("[data-new-workspace]"),
    focusCreate: () => focusMarked("[data-new-create]"),
  });
  const saveToCloud = useSaveToCloud({ cloud: devices.cloud, editor, project, workspace, label: () => collab.name, returnFocus, focusOpenRow });
  const picking = panel.view.pickTarget !== "" || background.view.picking;
  const endPick = () => {
    panel.endPick();
    background.endPick();
  };

  /** Focus lands on the first control (Stroke Paint), or on the panel itself
   * when it is empty. */
  const focusFirstControl = useCallback(() => {
    const aside = asideRef.current;
    if (!aside) {
      return;
    }
    const first =
      aside.querySelector<HTMLElement>("[data-first-focus]") ??
      aside.querySelector<HTMLElement>("input, button");
    const target = first ?? aside;
    // A control focused by the shortcut shows the focus ring even if the
    // webview does not count script focus as keyboard focus; the mark goes
    // when the focus does.
    target.focus({ focusVisible: true } as FocusOptions);
    if (document.activeElement !== target) {
      // The target handed focus on (the History list to its current row).
      return;
    }
    target.setAttribute("data-keyboard-focus", "");
    target.addEventListener("blur", () => target.removeAttribute("data-keyboard-focus"), {
      once: true,
    });
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const key = event.key.toLowerCase();
      if (
        !(event.shiftKey && (event.ctrlKey || event.metaKey)) ||
        (key !== "f" && key !== "d" && key !== "h" && key !== "l" && key !== "t")
      ) {
        return;
      }
      // Shift+Ctrl+T is the desktop's only: the browser keeps Chrome's key (`0074` criterion 15).
      if (key === "t" && !isTauri) {
        return;
      }
      event.preventDefault();
      if (getSession()?.pointer_is_down()) {
        return;
      }
      if (key === "t") {
        traceInfo.dismiss();
        shortcut("fonts");
        setOpen(true);
        focusCurrentFont();
        return;
      }
      traceInfo.dismiss();
      focusAfterShortcut.current = true;
      shortcut(
        key === "f" ? "style" : key === "h" ? "history" : key === "l" ? "layers" : "document",
      );
      setOpen(true);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [getSession, shortcut, setOpen, traceInfo]);

  useEffect(() => {
    if (open && focusAfterShortcut.current) {
      focusAfterShortcut.current = false;
      focusFirstControl();
    }
  }, [open, doc.view, focusFirstControl]);

  // A control that had keyboard focus can leave the tree when the selection or
  // the tool changes (the panel becomes empty or shows the Document section):
  // focus goes to the canvas, not to the page body (`0017` criterion 1).
  const focusInside = useRef(false);
  const content = doc.view.content;
  useEffect(() => {
    const aside = asideRef.current;
    if (focusInside.current && aside && !aside.contains(window.document.activeElement)) {
      focusInside.current = false;
      returnFocus();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [content, panel.view.scopeKey]);

  const historyScope = useHistoryScope(
    getSession,
    editor.syncRevision,
    editor.selectionCount,
    doc.view.content === "history",
  );
  const objectSubject = historyScope.scope === "object" ? historyScope.info : null;
  const historyTotal = doc.view.content === "history" ? historyCount(editor) : 0;
  const machinesDue = useMachinesDue(workbenches.machines.view);
  const manufacturing = workbenches.view;
  const contribution = contributionOf(workbenches.list, manufacturing?.process);
  const page = workbenches.list.page;
  // The Frame row's page API: its pick is per page, the rest asks the session (`specs/0118` 2b).
  const frame = useFramePage(
    output.session.get,
    output.session.sync,
    page.id ?? "",
    output.view?.frame ?? { enabled: false, cause: "Nothing to frame" },
    output.view?.start?.value === "head_position",
    editor.syncRevision,
  );
  // The kind chip sits in the header of the page-scoped tabs only (`specs/0098` criterion 6).
  const pageScoped = ["document", "style", "layers", "snapping", "grid", "sketches", "parameters", "materials", "fabrics", "fixtures"].includes(
    doc.view.content,
  );
  const subject =
    doc.view.content === "file"
      ? project.dirty
        ? "Unsaved changes"
        : ""
      : doc.view.content === "history"
      ? `${historyTotal} ${historyTotal === 1 ? "step" : "steps"}`
      : doc.view.content === "layers"
      ? (getSession()?.layers_subject() ?? "")
      : doc.view.content === "document"
      ? page.name
      : doc.view.content === "style"
        ? // A generated object is named by its kind ("Gear", "Box"; `specs/0141` UX notes §3); the
          // stock alone reads "Stock" (`specs/5mrn-cnc-stock-on-canvas` UX notes §4).
          editor.stockStyle
          ? "Stock"
          : (generators.view?.subject ?? panel.view.subject)
        : doc.view.content === "fonts"
          ? fontsSubject(editor.text.fonts)
          : doc.view.content === "library"
          ? librarySubject
          : doc.view.content === "share"
            ? collab.view.subject
            : doc.view.content === "fixtures"
              ? ((fixtures.view && selectedRow(fixtures.view)?.name) ?? "")
              : "";
  const activeLabel = doc.view.tabs.find((tab) => tab.name === doc.view.activeTab)?.label ?? "";
  // The About Trace tab is the frontend's, appended last so no other tab moves (UX notes 21.1).
  // The About tab of the open bar: About Trace, or About centre lines in the Node tool.
  const aboutTitle =
    traceInfo.tab === CNC_INFO_TAB ? CNC_INFO_TITLE : traceInfo.tab === CENTRE_INFO_TAB ? CENTRE_INFO_TITLE : TRACE_INFO_TITLE;
  const tabs = traceInfo.available
    ? [...doc.view.tabs, { name: traceInfo.tab, label: aboutTitle, tooltip: aboutTitle, enabled: true }]
    : doc.view.tabs;
  const aboutActive = traceInfo.available && traceInfo.active;
  const activeTab = aboutActive ? traceInfo.tab : doc.view.activeTab;
  /** A press on a tab (or Enter, Space on a focused one) shows the body with that tab. */
  const activate = (name: string) => {
    if (name === traceInfo.tab) {
      // Opened from the strip, not by an (i): Escape returns to the canvas (UX 6.1).
      if (traceInfo.tab === CNC_INFO_TAB && !traceInfo.active) forgetCncInfo();
      traceInfo.choose();
      return;
    }
    // Another strip tab was chosen: the (i) press is forgotten (Escape keeps it for the way back).
    forgetCncInfo();
    traceInfo.dismiss();
    setOpen(true);
    doc.pressTab(name);
  };
  /** "Edit material" in an operation's Settings: the Materials tab opens with that material unfolded. */
  const editMaterial = (id: string) => {
    materials.unfold(id);
    activate("materials");
  };
  /** An (i) press (`specs/hhhm-cnc-materials` UX 6.1): the About CNC materials page at `entry`. */
  const openCncInfo = (entry: string, origin: string) => {
    rememberCncInfo(entry, origin);
    traceInfo.choose();
  };
  return (
    // The shared buttons' tooltips open left in the panel, over the canvas (`docs/ui-elements.md`
    // §15).
    <CncInfoContext.Provider value={openCncInfo}>
    <PanelTooltipScope>
    <div className="flex h-full shrink-0 flex-col">
    <LibraryOpenSource
      getSession={getSession}
      sync={editor.sync}
      showNotice={editor.showHistoryNotice}
      revision={editor.syncRevision}
    />
    <Tabs
      value={activeTab}
      onValueChange={activate}
      orientation="vertical"
      // Hidden, the arrows only move the focus; Enter or Space opens the focused tab.
      activationMode={open ? "automatic" : "manual"}
      className="flex min-h-0 flex-1 shrink-0"
    >
      <PanelStrip
        tabs={tabs}
        active={activeTab}
        open={open}
        bodyId={panelId}
        fileDirty={project.dirty}
        fileRecovery={recovery.rows.length > 0}
        shareMark={membership.unread}
        machinesDue={machinesDue}
        desktop={isTauri}
        onToggle={(event) => {
          // A press on the collapse control ends picking too (`0040` UX notes).
          if (picking) {
            endPick();
          }
          setOpen(!open);
          // `detail` is 0 for keyboard activation, 1 or more for a click.
          if (event.detail > 0) {
            returnFocus();
          }
        }}
        snappingEnabled={snapping.view.enabled}
        onToggleSnapping={snapping.toggle}
        gridShown={grid.view.shown}
        onToggleGrid={grid.toggle}
        onActivate={activate}
        onReturnFocus={returnFocus}
      />
      <aside
        id={panelId}
        ref={asideRef}
        aria-label="Properties"
        tabIndex={-1}
        hidden={!open}
        onFocus={() => {
          focusInside.current = true;
        }}
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
            focusInside.current = false;
          }
        }}
        onMouseDown={(event) => {
          // A press on dead space (the heading, a label) must not leave the
          // focus on the panel, where the tool letters would do nothing: it
          // goes back to the canvas. A control keeps the press.
          if (
            !(event.target as HTMLElement).closest(
              "input, button, [role]:not([role=tabpanel]), select",
            )
          ) {
            event.preventDefault();
            returnFocus();
          }
        }}
        onPointerDownCapture={(event) => {
          // A press anywhere in the panel other than the eyedropper button ends
          // picking and writes nothing (`0017` criterion 26).
          if (picking && !(event.target as HTMLElement).closest("[data-eyedropper]")) {
            endPick();
          }
        }}
        onKeyDown={(event) => {
          // Escape in the panel (`0017` criterion 60): a running drag is
          // reverted first (`usePreviewGesture` takes the key before it gets
          // here); a field restores itself and returns focus; otherwise focus
          // returns to the canvas, unless a field already handled the key (its
          // `preventDefault`), as the hex field does for the slider it came from.
          // It never clears the selection and never reaches the canvas.
          if (panelHandlesEscape(event) && event.currentTarget.contains(event.target as Node)) {
            event.preventDefault();
            // Picking ends first and keeps the focus where it is.
            if (picking) {
              endPick();
              return;
            }
            returnFocus();
          }
        }}
        className="properties-panel flex h-full w-[290px] flex-col overflow-hidden bg-[var(--panel-bg)] outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      >
        <AccountStatus text={account.status || startOver.status || startHere.status} />
        <div className="box-content flex h-6 shrink-0 items-center justify-between gap-2 px-3 pt-3 pb-2">
          {aboutActive ? (
            <h2 className="shrink-0 text-sm font-normal text-[var(--toolbar-icon)]">{aboutTitle}</h2>
          ) : (
          <>
          <h2 className="shrink-0 text-sm font-normal text-[var(--toolbar-icon)]">{activeLabel}</h2>
          {doc.view.content === "history" && objectSubject ? (
            <ObjectSubject kind={objectSubject.kind} id={objectSubject.id} fullId={objectSubject.fullId} />
          ) : (
            <PanelSubject text={subject} />
          )}
          {pageScoped && page.id ? (
            <span
              role="img"
              aria-label={`${page.word} page`}
              className="shrink-0 text-[var(--panel-muted-fg)]"
            >
              <KindChip hidden size={12} kind={{ icon: page.icon, word: page.word, off: page.off }} />
            </span>
          ) : null}
          </>
          )}
        </div>
        {aboutActive ? (
          <div className="flex min-h-0 flex-1 flex-col px-3 pb-3">
            <TabsContent value={traceInfo.tab} tabIndex={-1} className="flex min-h-0 flex-1 flex-col outline-none">
              {traceInfo.tab === CNC_INFO_TAB ? (
                <CncInfoPage
                  onEscape={() => {
                    // Opened by an (i): back to its tab and field; from the strip: the canvas.
                    if (cncInfoHasOrigin()) traceInfo.dismiss();
                    else returnFocus();
                  }}
                />
              ) : traceInfo.tab === CENTRE_INFO_TAB ? (
                <CentreInfoPage onReturnFocus={returnFocus} />
              ) : (
                <TraceInfoPage onReturnFocus={returnFocus} />
              )}
            </TabsContent>
          </div>
        ) : (
        /* Keyed on the tab: the scroll position starts at the top on every
            tab change (criterion 19). */
        <div
          key={doc.view.activeTab}
          className={
            doc.view.content === "history" ||
            doc.view.content === "layers" ||
            doc.view.content === "fonts" ||
            doc.view.content === "library"
              ? // The tabs with an inner scroll area, the list: the header, the buttons
                // and the footer stay in view (`0020` criterion 43, `0050` criterion 3).
                // Operations is not one: its column scrolls as a whole, so the Fixture jobs
                // section, the summary and the View switch stay reachable (`0103` ux-notes 3.2).
                "flex min-h-0 flex-1 flex-col px-3 pb-3"
              : "properties-panel-body min-h-0 flex-1 px-3 pb-3"
          }
        >
          <TabsContent
            value={doc.view.activeTab}
            tabIndex={-1}
            // View only: the editing controls of Style, Document and Layers are inert and dimmed,
            // the pause pattern of a Document preview (ADR dqvc decision 3, UX notes §3).
            inert={viewOnly !== null && (doc.view.content === "style" || doc.view.content === "document" || doc.view.content === "layers")}
            className={
              (viewOnly !== null && (doc.view.content === "style" || doc.view.content === "document" || doc.view.content === "layers") ? "opacity-40 " : "") +
              (doc.view.content === "history" ||
              doc.view.content === "layers" ||
              doc.view.content === "fonts" ||
              doc.view.content === "library"
                ? "flex min-h-0 flex-1 flex-col outline-none"
                : "outline-none")
            }
          >
            {doc.view.content === "file" ? (
              <FileTab
                project={project}
                recovery={recovery}
                desktop={isTauri}
                version={appVersion()}
                tooltipFor={(command) => fileCommandTooltip(command, PLATFORM)}
                onReturnFocus={returnFocus}
                recent={isTauri ? <RecentDocuments recent={recentDocuments} onReturnFocus={returnFocus} /> : undefined}
                exportSvg={
                  <ExportSvgSection
                    project={project}
                    onReturnFocus={returnFocus}
                    hasClips={editor.clip.documentHasClips}
                  />
                }
                credits={<CreditsBlock getSession={getSession} revision={editor.syncRevision} />}
                preferences={
                  <PreferencesGroup getSession={getSession} revision={editor.syncRevision} onReturnFocus={returnFocus} />
                }
                extensions={<ExtensionsGroup workbenches={workbenches} />}
                diagnostics={<PenDisplaySection />}
                downloadCopy={
                  downloadCopyOffered(!isTauri, inWorkspaceDocument)
                    ? () => {
                        downloadCopy(editor.packProject(), project.info.fileName ?? "Untitled.curvyo");
                      }
                    : undefined
                }
                cloud={cloudList.sections.map((section) => (
                  <CloudSection
                    key={section.server}
                    section={section}
                    browser={!isTauri}
                    projectName={projectName(project.info.fileName).replace(/\.curvyo$/i, "")}
                    newWorkspace={newWorkspace}
                    saveToCloud={saveToCloud}
                    failure={isTauri ? "" : listFetch.failure}
                    onOpen={(id, open, keyboard) => openCloudRow(section, id, open, keyboard)}
                    recent={
                      section.recent.length > 0
                        ? (focusWorkspaces) => {
                            const recent = cloudRecentView(section, recentDeps);
                            return (
                              <CloudRecent
                                name={cloud_recent_section_name(section.shown)}
                                rows={recent.rows}
                                actionsGreyed={recent.actionsGreyed}
                                onOpen={recent.onOpen}
                                onRemove={recent.onRemove}
                                onClear={recent.onClear}
                                onCancel={recent.onCancel}
                                focusWorkspaces={focusWorkspaces}
                              />
                            );
                          }
                        : undefined
                    }
                  />
                ))}
                workspace={
                  // The browser shows the section while a workspace is open only; its list of
                  // workspaces is the cloud section (`specs/yccg-cloud` ux-notes 18.1).
                  isTauri || workspace.open ? (
                    <WorkspaceSection
                      workspace={workspace}
                      sharedLine={
                        // A browser's workspace is always a cloud workspace: the line is the link's
                        // own state or nothing (c1 UX pass 2, N1; `lib/workspaceHeaderWords.ts`).
                        // "Synced" only when settled; a room of my devices never says "Shared, n
                        // people" (c1 UX pass 3, N1 and N2).
                        (cloudHeaderWords({
                          openName: isTauri ? (collab.view.workspace?.name ?? workspace.name) : workspace.name,
                          viewName: collab.view.workspace?.name,
                          synced: syncedHeader(devicesForTabs, collab.view),
                          shared: collab.view.workspace?.headerLine,
                          membersMatched: roomMembership(devicesForTabs, collab.view).matched,
                          ownRoom: roomMembership(devicesForTabs, collab.view).own,
                          syncing: collab.view.workspace?.syncingLine,
                          offline: cloudList.offline,
                        }) || (isTauri ? undefined : ""))
                      }
                      documentLine={
                        collab.view.workspace?.openInWorkspace && (isTauri || viewIsOpens({ openName: workspace.name, viewName: collab.view.workspace.name }))
                          ? collab.view.workspace.documentLine
                          : undefined
                      }
                      devicesRemoved={devicesForTabs.view?.removed ? devicesForTabs.dismissRemoved : undefined}
                      onReturnFocus={returnFocus}
                      cloud={isTauri ? undefined : cloudOpen}
                      cloudThumbnails={isTauri ? undefined : cloudThumbnails}
                      keep={isTauri ? undefined : keep}
                    />
                  ) : undefined
                }
              />
            ) : doc.view.content === "share" ? (
              <ShareTab
                account={account}
                link={link}
                startOver={startOver}
                startHere={startHere}
                collab={collab}
                desktop={isTauri}
                makeWorkspace={makeWorkspace}
                visible={open}
                onReturnFocus={returnFocus}
                devices={devicesForTabs}
                membership={membership}
                workspace={
                  isTauri || workspace.open
                    ? {
                        open: workspace.open,
                        name: workspace.name,
                        documents: workspace.view.documents,
                        sync: workspaceSync,
                      }
                    : undefined
                }
              />
            ) : doc.view.content === "parameters" ? (
              <SketchParameters key={sketch.view.active ?? sketch.view.page} sketch={sketch} />
            ) : doc.view.content === "sketches" ? (
              <SketchesPanel key={`${sketch.view.page}:${sketch.view.active}`} sketch={sketch} pages={doc.view.pages} />
            ) : doc.view.content === "snapping" ? (
              <SnappingSection snapping={snapping} fixtures={fixtures} onReturnFocus={returnFocus}/>
            ) : doc.view.content === "grid" ? (
              <GridSection grid={grid} disabled={snapping.view.hasDrag} onReturnFocus={returnFocus}/>
            ) : doc.view.content === "document" ? (
              <>
              <DocumentSection
                registrationMarks={
                  printAndCut.marksOffered ? (
                    <Button icon={Plus}
                      onClick={() => {
                        printAndCut.addMarks();
                        returnFocus();
                      }} className="w-full"
                    >
                      Add registration marks
                    </Button>
                  ) : null
                }
                document={doc}
                formats={formats}
                background={background}
                workbenches={workbenches}
                machine={
                  manufacturing && contribution ? (
                    <ManifestTab
                      contribution={contribution}
                      pages={doc.view.pages}
                      view={manufacturing}
                      workbenches={workbenches}
                      onOpenMachines={() => activate("machines")}
                      onReturnFocus={returnFocus}
                    />
                  ) : page.off ? (
                    <SwitchedOffNotice word={page.word.replace(/ \(off\)$/, "")} />
                  ) : null
                }
                onReturnFocus={returnFocus}
              />
              <CameFromBlock
                getSession={getSession}
                pageId={doc.view.pages.find((p) => p.active)?.id}
                revision={editor.syncRevision}
                openInWorkspace={(path) => workspace.openAt(path, returnFocus)}
                openStored={workspace.openStored}
                openPath={workspace.openPath}
                showNotice={editor.showHistoryNotice}
              />
              </>
            ) : doc.view.content === "style" ? (
              outOfContext !== "" ? (
                // A move-only selection: the one muted line, every section hidden (`specs/0106`
                // criterion 11, UX notes §3).
                <div className="flex flex-col gap-4">
                  <p
                    role="note"
                    title={outOfContext}
                    className="mt-2 truncate text-xs text-[var(--panel-muted-fg)]"
                  >
                    {outOfContext}
                  </p>
                  {/* Linked clones out of context: the reduced block, select buttons only. */}
                  <CloneBlock clones={editor.clones} moveOnly onReturnFocus={returnFocus} onPressedAt={() => {}} />
                </div>
              ) : (
                <>
                  {/* The Test grid block of one selected grid: first, as the Generator block is
                      (`specs/0112` revision 2026-12-07, UX notes 17); none for a mixed selection. */}
                  {testGrid.view !== null && testGrid.view.group !== null ? (
                    <TestGridBlock tool={testGrid} view={testGrid.view} onNewMaterial={onNewMaterial} onReturnFocus={returnFocus} />
                  ) : null}
                  {/* The Generator block of a selected generated object: first, above the Style
                      sections (`specs/0141` UX notes §3). */}
                  <GeneratorBlock
                    api={generators}
                    presets={generatorPresets}
                    library={devicesForTabs.library}
                    onReturnFocus={returnFocus}
                    onOpenFonts={() => {
                      shortcut("fonts");
                      setOpen(true);
                      focusCurrentFont();
                    }}
                  />
                  <PlacedPageBlock text={placedPage} />
                  {/* A placed page has no style of its own: no Stroke, no Fill (`specs/0106`
                      criterion 12). */}
                  {editor.stockStyle ? (
                    <StockStyleBlock
                      stock={editor.stockStyle}
                      onThickness={editor.editStockThickness}
                      onIntoBed={editor.editStockIntoBed}
                      onReturnFocus={returnFocus}
                    />
                  ) : printAndCut.marks ? (
                    <RegistrationMarksBlock api={printAndCut} onReturnFocus={returnFocus} />
                  ) : placedPage === "" && generators.view?.pending !== true ? (
                    <ColourBlocksContext.Provider value={colourBlocks}>
                      <StyleSection
                        panel={panel}
                        gradient={gradient}
                        clones={editor.clones}
                        adjust={adjust}
                        sketchInstance={sketchInstance}
                        onShowPicture={() => {
                          // The jump (`specs/cb8k` criterion 37): the session opens the row; the
                          // list selects it, scrolls it into view and the picture row takes the focus.
                          const op = adjust.showInOperations();
                          if (op === null) return;
                          operationTools.reveal(op);
                          window.requestAnimationFrame(() =>
                            window.requestAnimationFrame(() =>
                              document.querySelector<HTMLElement>('[data-picture-row][aria-expanded="true"]')?.focus(),
                            ),
                          );
                        }}
                        onReturnFocus={returnFocus}
                      />
                    </ColourBlocksContext.Provider>
                  ) : null}
                  <CameFromBlock
                    getSession={getSession}
                    revision={editor.syncRevision}
                    openInWorkspace={(path) => workspace.openAt(path, returnFocus)}
                    openStored={workspace.openStored}
                    openPath={workspace.openPath}
                    showNotice={editor.showHistoryNotice}
                  />
                </>
              )
            ) : doc.view.content === "operations" ? (
              <PicturesContext.Provider value={{ adjust, onToggleBeforeAfter, onReturnFocus: returnFocus }}>
              <OperationsSection
                api={operations}
                selectionCount={editor.selectionCount}
                onReturnFocus={returnFocus}
                settings={operationSettings}
                tools={operationTools}
                onEditMaterial={editMaterial}
                fixtureJobs={
                  <FixtureJobsSection
                    api={fixtureJobs}
                    selectFixture={fixtures.select}
                    onPickMaterial={(id) => output.setFixtureMaterial(id)}
                    onReturnFocus={returnFocus}
                    pickRequest={fixturePickRequest}
                  />
                }
                notCut={printAndCut.view?.not_cut ?? null}
                printAndCut={
                  <PrintAndCutSection
                    api={printAndCut}
                    profileId={output.view?.send?.profileId ?? null}
                    address={output.view?.send?.address ?? ""}
                    onReturnFocus={returnFocus}
                  />
                }
                outputGroup={
                  <OutputGroup
                    api={output}
                    onReturnFocus={returnFocus}
                    onFixturePick={() => setFixturePickRequest((count) => count + 1)}
                    onUnfoldOperation={(id) => operationTools.reveal(id)}
                    onOpenOperation={(id, focus) => {
                      // A check's operation: its row selected, unfolded and scrolled into view in the
                      // list above; the focus goes to its first field once it is drawn.
                      operationTools.reveal(id);
                      window.requestAnimationFrame(() =>
                        window.requestAnimationFrame(() =>
                          document
                            .querySelector<HTMLElement>(
                              focus === "dither"
                                ? '[data-image-dither] [role="radio"][aria-checked="true"], [data-image-dither] [role="radio"]'
                                : focus === "lowest_power"
                                  ? '[data-image-field="lowest_power"] input'
                                  : "[data-row-body] input",
                            )
                            ?.focus(),
                        ),
                      );
                    }}
                  />
                }
              />
              </PicturesContext.Provider>
            ) : doc.view.content === "fixtures" ? (
              <FixturesTab api={fixtures} />
            ) : doc.view.content === "tools" && manufacturing ? (
              <CncToolsTab view={manufacturing} workbenches={workbenches} library={devicesForTabs.library} onReturnFocus={returnFocus} />
            ) : doc.view.content === "fabrics" ? (
              <FabricsTab workbenches={workbenches} library={devicesForTabs.library} onReturnFocus={returnFocus} />
            ) : doc.view.content === "machines" ? (
              <MachinesTab workbenches={workbenches} onReturnFocus={returnFocus} library={devicesForTabs.library} connectors={connectors} enrol={enrol} otherTab={devicesForTabs.tabReason} />
            ) : doc.view.content === "materials" && workbenches.cutterMaterials.view.hpgl !== undefined ? (
              // `specs/0159` UX 21.1: a plotter page's Materials tab lists its machine's cutter materials.
              <CutterMaterialsTab workbenches={workbenches} library={devicesForTabs.library} onReturnFocus={returnFocus} />
            ) : doc.view.content === "materials" ? (
              <MaterialsTab api={materials} library={devicesForTabs.library} onReturnFocus={returnFocus} />
            ) : doc.view.content === "layers" ? (
              <LayersTab
                getSession={getSession}
                syncRevision={editor.syncRevision}
                sync={editor.sync}
                shown={open}
                showNotice={editor.showHistoryNotice}
                onReturnFocus={returnFocus}
                onLinkedClone={() => editor.clones.apply("linked-clone", "layers")}
              />
            ) : doc.view.content === "fonts" ? (
              <FontsTab
                data={editor.text.fonts}
                onPick={editor.text.pickFont}
                onPickFamily={editor.text.pickFamily}
                onReturnFocus={() => {
                  if (sketch.view.workbench === "vector" && editor.text.editing) {
                    editor.text.sinkRef.current?.focus();
                  } else {
                    returnFocus();
                  }
                }}
                onShown={editor.text.listHostFonts}
                textsUsingFamily={editor.text.textsUsingFamily}
                sync={devicesForTabs.library}
                layout={textLayout}
              />
            ) : doc.view.content === "library" ? (
              <LibraryTab
                getSession={getSession}
                sync={editor.sync}
                canvasRef={editor.canvasRef}
                showNotice={editor.showHistoryNotice}
                onSubject={setLibrarySubject}
                onReturnFocus={returnFocus}
              />
            ) : doc.view.content === "history" ? (
              <HistoryTab
                editor={editor}
                shown={open}
                onReturnFocus={returnFocus}
                historyScope={historyScope}
              />
            ) : null}
          </TabsContent>
        </div>
        )}
        {!aboutActive && doc.view.content === "operations" && output.view?.send ? (
          // The fixed footer under the column's scroll: Stop is never scrolled away (`specs/0118` W1).
          <MachineControls
            frame={frame}
            profileId={output.view.send.profileId}
            address={output.view.send.address}
            family={output.view.send.family}
            profile={
              manufacturing?.machine
                ? {
                    laserMode: manufacturing.machine.copy.laser_mode,
                    maxPower: manufacturing.machine.copy.max_power,
                  }
                : null
            }
            // A family page has no Start pick; CNC (`0161` 79) and plotter pages (`0159` 99) send
            // and share the footer of Start / Resume, Pause and Stop.
            cnc={
              output.view.start === null
                ? {
                    pausedLine: (answered) => output.session.get()?.cnc_paused_line(answered) ?? null,
                    waitLine: (shown) => output.session.get()?.cnc_wait_line(shown) ?? null,
                    // `specs/3q0n` S15-C6, S15-C10: the You rows the fixtures add to Start.
                    youRows: output.view.youRows,
                  }
                : null
            }
            controls={output.view.controls}
            holdsRamp={() => output.session.get()?.active_page_holds_ramp() ?? false}
            outputsView={(addons, jobState, pins) => workbenches.machines.outputsView(output.view?.send?.profileId ?? "", addons, jobState, pins)}
          />
        ) : null}
      </aside>
    </Tabs>
    </div>
    </PanelTooltipScope>
    </CncInfoContext.Provider>
  );
}

/** The notice on a laser page whose extension is switched off (`specs/0098` criterion 18 b), in
 * place of the Machine and Fixtures blocks. */
function SwitchedOffNotice({ word }: { word: string }) {
  return (
    <div
      role="status"
      className="flex items-start gap-2 rounded-[5px] p-2 text-xs text-[var(--toolbar-icon)]"
      style={{
        background: "var(--toolbar-bg)",
        border: "1px solid color-mix(in srgb, var(--toolbar-icon) 25%, transparent)",
      }}
    >
      <TriangleAlert {...GLYPH} aria-hidden className="shrink-0" />
      {`${word} workbench is switched off`}
    </div>
  );
}

/** The subject line of the Object scope: the kind (it shortens with an ellipsis) and the first
 * 6 characters of the id (never shortened); the tooltip has the kind and the full id as text
 * that can be selected (`specs/0041-object-history` criterion 2). */
function ObjectSubject({ kind, id, fullId }: { kind: string; id: string; fullId: string }) {
  return (
    <Tooltip
      side="left"
      content={
        <span className="select-text">
          {kind}, id {fullId}
        </span>
      }
    >
      <p className="flex min-w-0 max-w-[120px] gap-1 text-xs text-[var(--panel-muted-fg)]">
        <span className="min-w-0 truncate">{kind}</span>
        <span className="shrink-0 select-text font-mono">{id}</span>
      </p>
    </Tooltip>
  );
}

/** The subject line at the right of the header row: 12 px muted, one line, the
 * full text in a tooltip. It takes the rest of the header after the tabs (design
 * system, "Properties panel: tabs"), so "Compound path" fits at 800 px (`0054` UX
 * review); a longer text such as "Clone of Path 3f9a1c" is still cut with an ellipsis. */
function PanelSubject({ text }: { text: string }) {
  if (text === "") {
    return null;
  }
  return (
    <Tooltip side="left" content={text}>
      <p className="min-w-0 flex-1 truncate text-right text-xs text-[var(--panel-muted-fg)]">{text}</p>
    </Tooltip>
  );
}

/** The number of steps for the subject line of the History tab. */
function historyCount(editor: EditorSession): number {
  // `syncRevision` makes this read again after every change of the session.
  void editor.syncRevision;
  return editor.getSession()?.history_len() ?? 0;
}

/** A selected placed page's Style block (`specs/0100` criterion 17): "Placed page of Coaster."
 * and no buttons; nothing otherwise. */
function PlacedPageBlock({ text }: { text: string }) {
  if (!text) return null;
  return (
    <div role="group" aria-label="Placed page" className="flex items-start gap-1 text-sm text-[var(--toolbar-icon)]">
      <Frame {...GLYPH} aria-hidden className="mt-0.5 shrink-0" />
      <span>{text}</span>
    </div>
  );
}
