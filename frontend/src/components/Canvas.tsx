import { WidthPointEntry, WidthWheelReadout } from "@/components/WidthPointEntry";
import type { FitCue } from "@/lib/fixtureRows";
import { GradientOverlay } from "@/components/GradientOverlay";
import { MeasureOverlay } from "@/components/MeasureOverlay";
import type { GradientApi } from "@/hooks/useGradient";
import type { SketchApi } from "@/hooks/useSketch";
import { SketchAnnotations } from "@/components/sketch/SketchAnnotations";
import { SketchEntryBox, SketchModeLabel } from "@/components/sketch/SketchCanvasChips";
import { Link, Unlink } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { type PointerEvent as ReactPointerEvent, useEffect, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";

import type { AddPageSource } from "@/components/AddPagePlus";
import type { PageLabelActions } from "@/components/PageFrames";
import { PageFrames } from "@/components/PageFrames";
import { FixtureLabels } from "@/components/FixtureLabels";
import { PickOverlay } from "@/components/PickOverlay";
import { JobReferenceLabels } from "@/components/JobReferenceLabels";
import { PrintAndCutLabels } from "@/components/PrintAndCutLabels";
import { PlacedPageTags } from "@/components/PlacedPageTags";
import { EditHintChip } from "@/components/EditHintChip";
import { HandleHintChip } from "@/components/HandleHintChip";
import { StartsHereChip } from "@/components/StartsHereChip";
import { KeyHintChip } from "@/components/KeyHintChip";
import { CloneTags } from "@/components/CloneTags";
import { FontMissingTags } from "@/components/FontMissingTags";
import { TextSink } from "@/components/TextSink";
import { MoveBadges } from "@/components/MoveBadges";
import { PickSetBadge } from "@/components/PickSetBadge";
import { NudgeReadout } from "@/components/NudgeReadout";
import { liveReadoutVisible } from "@/lib/operationRows";
import { NodeContextMenu } from "@/components/NodeToolbar";
import { MAC } from "@/hooks/useHistory";
import { MoveEntryChip } from "@/components/MoveEntryChip";
import { OffsetEntryChip } from "@/components/OffsetEntryChip";
import { PenEntryChip } from "@/components/PenEntryChip";
import { PlacementChip } from "@/components/PlacementChip";
import { SelectionAnnouncer } from "@/components/SelectionAnnouncer";
import { TextPathEntryChip } from "@/components/TextPathEntryChip";
import { TilingEntryChip } from "@/components/TilingEntryChip";
import { SketchKnobEntryChip } from "@/components/SketchKnobEntryChip";
import { TransformEntryChip } from "@/components/TransformEntryChip";
import type { EditorSession, LiveReadout } from "@/hooks/useEditorSession";
import type { ValueStore } from "@/lib/valueStore";
import { ColourPickChip } from "@/components/ColourPickChip";
import { PenHintChip } from "@/components/PenHintChip";
import { useFileDrop } from "@/hooks/useFileDrop";
import { clipboard_notice } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { usePenCue } from "@/hooks/usePenCue";
import type { DroppedFiles } from "@/hooks/useProject";
import { cursorForHint } from "@/lib/cursors";
import { focusMode, useFocusMode } from "@/hooks/useFocusPoint";
import { NODE_CANVAS_DESCRIPTION } from "@/lib/nodeEditText";
import { isClick } from "@/lib/focusPoint";
import { continueDrag } from "@/lib/continueDrag";
import { createDragRoute } from "@/lib/continueDragRoute";
import { createMarkRoute, markDrag } from "@/lib/referenceMarkDrag";
import { ReferenceMarks } from "@/components/ReferenceMarks";
import { isContextMenuKey } from "@/lib/centreLinesText";
import { operationBarOpen } from "@/lib/nodeEditText";
import { type Rect, placeReadout } from "@/lib/readoutPlacement";

/** The readout's constant screen-space offset from its anchor, up and to
 * the right (`specs/0005-object-transform/specification.md`'s UX notes:
 * 12px, anchored to the pointer so it stays readable while a rotate drag
 * swings the handle through an arc). */
const READOUT_OFFSET_PX = 12;

/** The tool rail's clearance from the canvas's left edge, px: the readout is
 * never drawn under it. */
const TOOL_RAIL_CLEAR_PX = 120;
/** The properties panel's collapse tab sits on the canvas's right edge: a chip
 * never reaches into the last 14 px, so it cannot cover the tab when the
 * pointer leaves the canvas over the panel. */
const PANEL_TAB_CLEAR_PX = 14;

interface CanvasProps {
  sketch: SketchApi;
  editor: EditorSession;
  /** The gradient fill's handles, readout and entry box (`specs/0124-gradient-fill`). */
  gradient: GradientApi;
  /** Files dropped on the canvas (`specs/0058-bitmap-import` criterion 4). */
  onDropFiles?: (dropped: DroppedFiles) => void;
  /** Drawn over the canvas, in its coordinates: the other participants' marks (`0092`). */
  overlay?: React.ReactNode;
  /** False in a manufacturing workbench: the drawing's page borders and names are absent there (`specs/0093` UX notes §3). */
  showPageFrames?: boolean;
  /** The pointer is over an operation row of a canvas drag: the move readout is not drawn (`specs/0101` UX notes 6.3). */
  overOperationRow?: boolean;
  /** The fit cue of the move in flight (`specs/0102` 7.2). */
  fitCue?: FitCue | null;
  /** The Operations view toggle in a laser page's label (`specs/0111` criterion 15). */
  onToggleOperationsView?: (page: string) => void;
  /** The Toolpath view toggle beside it (`specs/0029` criterion 8). */
  onToggleToolpathView?: (page: string) => void;
  /** The Add page plus at the next page's place (`specs/7v46-add-page-plus`). */
  addPage?: AddPageSource;
  /** The machine button, Rename and Delete of the page labels (`specs/7v46-add-page-plus`). */
  pageLabels?: PageLabelActions;
}

/**
 * Hosts the `curvyo-editor-wasm` module's `<canvas>` (ADR 0001 §3):
 * forwards pointer/keyboard input into the attached `WasmSession` and
 * lets it render every frame — no editing logic lives here, matching
 * `curvyo-ui-core`'s own "the frontend... holds no editing logic of its
 * own" (ADR 0001 §1/§2).
 *
 * Fills the window body edge-to-edge, no margin/border/frame — the tool
 * rail and contextual toolbar dock beside/above it, they never shrink it
 * (`specs/0001-project-file-foundation`'s "chrome never frames the canvas"
 * precedent, reaffirmed by `docs/design-system.md`).
 */
export function Canvas({
  editor,
  gradient,
  sketch,
  onDropFiles,
  overlay,
  showPageFrames = true,
  overOperationRow = false,
  fitCue = null,
  onToggleOperationsView,
  onToggleToolpathView,
  addPage,
  pageLabels,
}: CanvasProps) {
  const penCue = usePenCue(editor);
  // The Focus point mode (`specs/0118` W57): a primary click sends a go to point and selects
  // nothing; a drag does nothing; pan and zoom stay as built. A tool change ends the mode (W56).
  const focusing = useFocusMode();
  const focusDown = useRef<{ id: number; x: number; y: number } | null>(null);
  useEffect(() => focusMode.end(), [editor.tool]);
  // The Continue job's entry ring is a handle on a mill (`specs/x0k2-continue-job` adrs X18): the route only
  // forwards the pointer; a press within 16 px of the ring wins over everything under it (ux-notes 6, X46).
  const dragRoute = useMemo(() => createDragRoute(continueDrag, () => editor.getSession(), () => editor.onPointerLeave()), [editor]);
  const dragView = useSyncExternalStore(continueDrag.subscribe, continueDrag.view);
  // A laser job's reference crosses are handles in the Select tool (`specs/x0k2-continue-job` criterion 36, ux-notes
  // 18.4): the session says what a press grabs (objects win), one drop is one undo step, Escape puts the mark back.
  const markRoute = useMemo(() => createMarkRoute(markDrag), []);
  const markView = useSyncExternalStore(markDrag.subscribe, markDrag.view);
  useEffect(() => {
    markDrag.bind({
      at: ([x, y]) => editor.getSession()?.reference_mark_at(x, y) ?? -1,
      drop: (index, [x, y]) => {
        if (editor.getSession()?.drop_reference_mark(index, x, y)) editor.sync();
      },
    });
    return () => markDrag.bind(null);
  }, [editor]);
  const takesFocusPress = (event: ReactPointerEvent<HTMLCanvasElement>) =>
    focusing && event.button === 0 && !editor.isSpaceHeld && !editor.isPanning;
  const onCanvasPointerDown = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    if (!editor.isSpaceHeld && !editor.isPanning && (dragRoute.down(event) || markRoute.down(event))) return;
    if (!takesFocusPress(event)) {
      editor.onPointerDown(event);
      return;
    }
    event.preventDefault();
    if (event.isPrimary) focusDown.current = { id: event.pointerId, x: event.clientX, y: event.clientY };
  };
  const onCanvasPointerUp = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    if (dragRoute.up(event) || markRoute.up(event)) return;
    const down = focusDown.current;
    if (down === null || down.id !== event.pointerId) {
      editor.onPointerUp(event);
      return;
    }
    focusDown.current = null;
    if (!isClick(down, { x: event.clientX, y: event.clientY })) return;
    const box = event.currentTarget.getBoundingClientRect();
    const point = editor.getSession()?.screen_to_document(event.clientX - box.left, event.clientY - box.top);
    if (point === undefined) return;
    const { x, y } = point;
    point.free();
    focusMode.press(x, y);
  };
  const onCanvasPointerMove = (event: ReactPointerEvent<HTMLCanvasElement>) => {
    // A pan keeps its moves; over the ring the editor gets none (no hover outline beside the grab cursor).
    if (!editor.isPanning && !editor.isSpaceHeld && (dragRoute.move(event) || markRoute.move(event))) return;
    // The mode draws no hover outline, no handle and no marquee; a pan goes on as built.
    if (focusing && !editor.isPanning && !editor.isSpaceHeld) return;
    editor.onPointerMove(event);
  };
  const drop = useFileDrop(editor.canvasRef, onDropFiles, () =>
    editor.showHistoryNotice(clipboard_notice("link", ""), 5000, "canvas", "alert"),
  );
  return (
    <div
      ref={editor.containerRef}
      {...drop.handlers}
      tabIndex={0}
      aria-description={editor.tool === "node" ? NODE_CANVAS_DESCRIPTION : undefined}
      onKeyDown={(event) => {
        // Escape during a reference mark's drag puts the mark back; nothing else reacts to that press.
        if (event.key === "Escape" && markDrag.cancel()) {
          event.preventDefault();
          event.stopPropagation();
          return;
        }
        // Escape ends the Focus point mode before the selection clears (W64), one step per press.
        if (event.key === "Escape" && focusMode.get()) {
          event.preventDefault();
          event.stopPropagation();
          focusMode.end();
          return;
        }
        // Shift+F10 or the Menu key opens the Select context menu at the centre of the selection
        // box (`specs/0117-centre-lines` UX notes §1); the canvas itself never receives the key.
        // The open Centre lines bar: Enter applies, Escape cancels (`0117` UX notes §7).
        if (event.target === event.currentTarget && editor.centreLines.open && (event.key === "Enter" || event.key === "Escape")) {
          event.preventDefault();
          event.stopPropagation();
          if (event.key === "Enter") {
            editor.centreLines.apply();
          } else if (editor.centreLines.applying) {
            editor.centreLines.stop();
          } else {
            editor.centreLines.cancel();
          }
          return;
        }
        if (event.target === event.currentTarget && isContextMenuKey(event) && (editor.tool === "select" || editor.tool === "node")) {
          event.preventDefault();
          const canvas = editor.canvasRef.current;
          const [left, top, right, bottom] = editor.getSession()?.centre_lines_anchor() ?? [];
          if (canvas) {
            const box = canvas.getBoundingClientRect();
            const [x, y] =
              right === undefined
                ? [box.width / 2, box.height / 2]
                : [(left + right) / 2, (top + bottom) / 2];
            canvas.dispatchEvent(
              new MouseEvent("contextmenu", {
                bubbles: true,
                cancelable: true,
                button: 2,
                clientX: box.left + x,
                clientY: box.top + y,
              }),
            );
          }
          return;
        }
        editor.onKeyDown(event);
      }}
      onKeyUp={editor.onKeyUp}
      onBlur={editor.onContainerBlur}
      // Transform-handle cursors (`object-transform`): only the Select
      // tool ever reports a non-default hint, and a pan gesture (grab
      // cursors above) always wins.
      style={
        editor.isPanning || editor.isSpaceHeld
          ? undefined
          : dragView.cursor !== null
            ? // The entry ring of the Continue job: grab over it, grabbing while held (ux-notes 6).
              { cursor: dragView.cursor }
          : markView.hot !== null
            ? // A reference mark of the job: move over it and while held (ux-notes 18.4).
              { cursor: "move" }
          : focusing
            ? // The crosshair over the whole canvas while the Focus point mode is on (W57).
              { cursor: "crosshair" }
          : // Rust decides the Sketch cursor (hit, draggable, drag in progress); CSS only shows it.
            { cursor: sketch.view.workbench === "sketch" ? (sketch.view.cursor ?? "default") : cursorForHint(editor.cursorHint) }
      }
      // A keyboard focus on the canvas shows the one 2 px ring, inset, over the overlays (0164
      // F30): drawn by a pseudo-element so the canvas element does not hide it.
      className={`relative flex-1 outline-none focus-visible:after:pointer-events-none focus-visible:after:absolute focus-visible:after:inset-0 focus-visible:after:z-50 focus-visible:after:ring-2 focus-visible:after:ring-inset focus-visible:after:ring-[var(--editor-accent)] ${
        // Pan cursor convention (`docs/design-system.md`): grabbing for
        // the duration of a drag-pan, open-hand from the moment Space is
        // held (even before any drag motion) — both override whatever
        // cursor the active tool would otherwise show, for exactly the
        // pan's duration (acceptance criteria 3, 4).
        editor.isPanning
          ? "cursor-grabbing"
          : editor.isSpaceHeld
            ? "cursor-grab"
            : editor.tool === "pen"
              ? penCue.kind === "close"
                ? "canvas-cursor-pen-close"
                : penCue.kind === "continue"
                  ? "canvas-cursor-pen-continue"
                  : penCue.kind === "join"
                    ? "canvas-cursor-pen-join"
                    : "canvas-cursor-pen"
              : editor.tool === "rectangle" ||
                  editor.tool === "ellipse" ||
                  editor.tool === "polygon-star" ||
                  editor.tool === "measure" ||
                  editor.tool === "test-grid" ||
                  // The QR code tool always has a code armed.
                  editor.tool === "qr-code" ||
                  // The crosshair only while a generator is armed (`0151` slice 1).
                  (editor.tool === "generators" && (editor.getSession()?.generator_kind() ?? "") !== "") ||
                  editor.tool === "pencil"
                ? // The creation tools and Measure show their crosshair everywhere, over
                  // existing objects too (`unified-object-editing` criterion 25, customer
                  // feedback on PR #243).
                  "cursor-crosshair"
                : editor.tool === "text"
                  ? // The I-beam everywhere in the Text tool (`0074`, UX notes §1).
                    "cursor-text"
                  : "cursor-default"
      }`}
    >
      {/* The context-menu wrapper stays mounted across both tools —
          see NodeContextMenu's own doc comment: swapping it in/out by
          tool would move <canvas> to a different tree position and
          React would remount it, dropping the WasmSession's attached
          wgpu surface. */}
      <NodeContextMenu
        disabled={
          sketch.view.workbench === "sketch" ||
          (editor.tool !== "node" && editor.tool !== "select") ||
          editor.cursorHint === "eyedropper" ||
          editor.cursorHint === "pick-carrier" ||
          // No menu under a preview (`0172` criterion 98, UX notes D12).
          operationBarOpen({ simplify: editor.simplify.view.open, smartSimplify: editor.smartSimplify.view.open, smallPaths: editor.smallPaths.view.open, roundCorners: editor.roundCorners.view.open })
        }
        edit={{
          input: {
            mac: MAC,
            tool: editor.tool === "node" ? "node" : "select",
            objectsSelected: editor.selectionCount > 0,
            nodesSelected: editor.nodeToolbarState.selectedNodes > 0,
            barOpen: false, // the menu does not open while a bar is open (`0172` criterion 98)
          },
          readHeld: editor.clipboardHeld,
          press: editor.pressEditItem,
        }}
        select={{
          shown: editor.tool === "select",
          centreLinesEnabled: editor.selectBar.centreLinesEnabled,
          onCentreLines: editor.centreLines.press,
          stock: { state: editor.stockState, onToggle: editor.toggleStock },
        }}
        centreLines={
          editor.centreLines.open
            ? undefined
            : { enabled: editor.selectBar.centreLinesEnabled, onPress: editor.centreLines.press, shown: editor.selectionCount > 0 }
        }
        state={editor.nodeToolbarState}
        actions={{
          insertSelected: editor.insertSelected,
          insertNodes: editor.insertNodes,
          divide: editor.divide,
          // The menu has no notice slot of its own: what Delete, keep shape and Clean up have to
          // say goes to the canvas slot, as for their keys (`0172` UX notes 19.2, 19.3).
          deleteKeepShape: () => {
            const text = editor.deleteKeepShape();
            if (text !== null) editor.showHistoryNotice(text, 5000, "canvas", text.startsWith("Not deleted") ? "alert" : "status");
            return text;
          },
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
          },
          reduce: { simplifyEnabled: editor.direction.reverseEnabled, simplify: editor.simplify.open, smallPathsEnabled: editor.selectionCount > 0, smallPaths: editor.smallPaths.open, smartEnabled: editor.direction.reverseEnabled, smart: editor.smartSimplify.open, cleanUpShown: editor.cleanUp.shown, cleanUp: () => {
            const text = editor.cleanUp.press();
            if (text !== null) editor.showHistoryNotice(text, 3000, "canvas", "status");
            return text;
          } },
        }}
      >
        <canvas
          ref={editor.canvasRef}
          // Wider than its box by the part a side pane lies over (`specs/0077-font-preview`
          // criterion 2): the split never resizes the canvas.
          className="block h-full w-[calc(100%+var(--canvas-overhang,0px))] max-w-none"
          onPointerDown={onCanvasPointerDown}
          onPointerMove={onCanvasPointerMove}
          onPointerUp={onCanvasPointerUp}
          onPointerLeave={() => {
            dragRoute.leave();
            markRoute.leave();
            editor.onPointerLeave();
          }}
          onLostPointerCapture={(event) => {
            // A capture lost without a cancel ends the drag like one: the entry returns.
            dragRoute.cancel(event);
            markRoute.cancel(event);
          }}
          onPointerCancel={(event) => {
            if (!dragRoute.cancel(event) && !markRoute.cancel(event)) editor.onPointerCancel();
          }}
          onContextMenu={(event) => {
            // The pen and shape tools have no context menu of their own
            // (UX notes: the node tool's six actions are the only
            // ones); suppress the browser's native menu either way so a
            // right-click never interrupts drawing. `NodeContextMenu`
            // itself prevents default for its own (node-tool-only) menu.
            if ((editor.tool !== "node" && editor.tool !== "select") || editor.cursorHint === "eyedropper") {
              event.preventDefault();
            } else {
              editor.onCanvasMenuOpen(event);
            }
            // A right click ends pick mode of text on path without a change (`0080` UX notes §2).
            if (editor.cursorHint === "pick-carrier") {
              event.preventDefault();
              editor.cancelTextPathPick();
            }
          }}
          style={{ background: "var(--pasteboard-bg)" }}
        />

      </NodeContextMenu>
      {showPageFrames && <PageFrames getSession={editor.getSession} dropTarget={editor.moveBadges.dropTarget} onToggleOperationsView={onToggleOperationsView} onToggleToolpathView={onToggleToolpathView} addPage={addPage} labels={pageLabels} />}
      {showPageFrames && <PlacedPageTags getSession={editor.getSession} />}
      {showPageFrames && <FixtureLabels getSession={editor.getSession} />}
      {showPageFrames && <PickOverlay getSession={editor.getSession} />}
      {showPageFrames && <PrintAndCutLabels getSession={editor.getSession} />}
      {showPageFrames && <JobReferenceLabels getSession={editor.getSession} />}
      {showPageFrames && <ReferenceMarks getSession={editor.getSession} />}
      <SketchAnnotations sketch={sketch} />
      {sketch.view.workbench !== "sketch" && (
        <MeasureOverlay getSession={editor.getSession} measuring={editor.tool === "measure"} />
      )}
      {sketch.view.workbench !== "sketch" && <GradientOverlay gradient={gradient} containerRef={editor.containerRef} />}
      <SketchModeLabel sketch={sketch} containerRef={editor.containerRef} />
      <SketchEntryBox sketch={sketch} containerRef={editor.containerRef} />
      {/* The drop cue: a 2px dashed accent outline inside the viewport while files hover over the
          canvas (`specs/0058-bitmap-import` UX notes, "Drag and drop"). No text, no animation. */}
      {drop.over && (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-0 z-10"
          style={{ outline: "2px dashed var(--accent)", outlineOffset: "-2px" }}
        />
      )}
      {editor.transformEntry && (
        // Keyed by the handle so a different entry starts with fresh text,
        // while a zoom or pan (same handle, new position) keeps what was typed.
        <TransformEntryChip
          key={`${editor.transformEntry.kind}:${editor.transformEntry.fields
            .map((f) => f.name + f.prefill)
            .join("|")}`}
          entry={editor.transformEntry}
          containerRef={editor.containerRef}
          onCommit={editor.commitTransformEntry}
          onCancel={editor.cancelTransformEntry}
          onLinked={editor.transformEntryLinked}
          onMirrorLine={editor.transformEntryMirrorLine}
        />
      )}
      {editor.textPathEntry && (
        // Keyed by the values it opened with: a reopen starts with fresh text, a zoom or pan
        // (same values, new position) keeps what was typed.
        <TextPathEntryChip
          key={`${editor.textPathEntry.position}|${editor.textPathEntry.distance}`}
          entry={editor.textPathEntry}
          containerRef={editor.containerRef}
          onCommit={editor.commitTextPathEntry}
          onCancel={editor.cancelTextPathEntry}
          onSide={editor.textPathEntrySide}
          onLine={editor.textPathEntryLine}
          onMirror={editor.textPathEntryMirror}
        />
      )}
      {editor.tiling.entry && editor.tiling.recipe && (
        <TilingEntryChip
          key={editor.tiling.entry.handle}
          entry={editor.tiling.entry}
          recipe={editor.tiling.recipe}
          tiling={editor.tiling}
          containerRef={editor.containerRef}
        />
      )}
      <SketchKnobEntryChip editor={editor} />
      {editor.moveEntry && (
        <MoveEntryChip
          entry={editor.moveEntry}
          containerRef={editor.containerRef}
          onCommit={editor.commitMoveEntry}
          onCancel={editor.cancelTransformEntry}
          onMode={editor.setMoveChipAbsolute}
          onReference={editor.setMoveReference}
          onRadioHover={editor.setMoveRadioHover}
          onCommitAt={editor.commitMoveEntryAt}
          markHover={editor.moveMarkHover}
          onMarkClick={editor.setMarkClickHandler}
        />
      )}
      {editor.placement.chip && (
        <PlacementChip
          placement={editor.placement}
          chip={editor.placement.chip}
          containerRef={editor.containerRef}
        />
      )}
      {editor.penEntry.chip && (
        <PenEntryChip
          penEntry={editor.penEntry}
          chip={editor.penEntry.chip}
          containerRef={editor.containerRef}
        />
      )}
      {/* The Pen entry chip's polite live region, always mounted (`0072` criterion 34). */}
      <div aria-live="polite" role="status" className="sr-only">
        <span key={editor.penEntry.announcement.id}>{editor.penEntry.announcement.text}</span>
      </div>
      {/* The placement's polite live region, always mounted (`0052` criterion 30). */}
      <div aria-live="polite" role="status" className="sr-only">
        <span key={editor.placement.announcement.id}>{editor.placement.announcement.text}</span>
      </div>
      {editor.tool === "offset" && editor.offset.view.chipOpen && (
        <OffsetEntryChip offset={editor.offset} containerRef={editor.containerRef} />
      )}
      <HandleHintChip
        // A press picks a colour while the eyedropper is on: no move to promise.
        hint={editor.cursorHint === "eyedropper" ? "" : editor.handleHint}
        cornerLines={editor.cornerHintLines}
        containerRef={editor.containerRef}
      />
      <StartsHereChip
        active={editor.direction.showing && (editor.tool === "node" || editor.tool === "select")}
        getSession={editor.getSession}
        containerRef={editor.containerRef}
      />
      <KeyHintChip hint={editor.keyHint} containerRef={editor.containerRef} />
      <NudgeReadout feedback={editor.nudgeFeedback} containerRef={editor.containerRef} />
      <NudgeReadout
        feedback={{ readout: editor.text.kernReadout, announcement: editor.text.kernReadout?.text ?? "" }}
        containerRef={editor.containerRef}
      />
      {/* "Put on path" after a text is put on a carrier (`specs/0080-text-on-path` UX notes §2). */}
      <SelectionAnnouncer text={editor.text.pathAnnouncement.text} seq={editor.text.pathAnnouncement.seq} />
      <SelectionAnnouncer
        text={editor.selectionAnnouncement}
        seq={editor.selectionAnnouncementSeq}
      />
      <EditHintChip
        hint={editor.editHint}
        polygon={editor.selectBar.pointsShown && !editor.selectBar.ratioShown}
        containerRef={editor.containerRef}
        onDismiss={editor.dismissEditHint}
      />
      <WidthPointEntry
        entry={editor.widthEntry}
        onCommit={editor.commitWidthEntry}
        onClose={editor.closeWidthEntry}
        containerRef={editor.containerRef}
      />
      <WidthWheelReadout readout={editor.widthWheelReadout} containerRef={editor.containerRef} />
      <PenHintChip cue={penCue} containerRef={editor.containerRef} />
      <MoveBadges badges={editor.moveBadges} containerRef={editor.containerRef} fit={fitCue} />
      <PickSetBadge at={editor.text.pickBadge} />
      <CloneTags tags={editor.clones.tags} />
      <FontMissingTags marks={editor.text.missingMarks} hidden={editor.isPanning} />
      <TextSink text={editor.text} mounted={sketch.view.workbench === "vector" && editor.tool === "text"} />
      <ColourPickChip
        active={editor.cursorHint === "eyedropper"}
        getSession={editor.getSession}
        viewKey={editor.zoomKey}
        containerRef={editor.containerRef}
      />
      <LiveReadoutLayer store={editor.liveReadout} hidden={overOperationRow} containerRef={editor.containerRef} />
      {overlay}
    </div>
  );
}

/** The floating Select bar's rectangle in the canvas's own coordinates, or
 * `null` when no bar is shown. */
function measureBar(container: HTMLElement): Rect | null {
  const bar = container.parentElement?.querySelector("[data-context-bar]");
  if (!bar) {
    return null;
  }
  const outer = container.getBoundingClientRect();
  const box = bar.getBoundingClientRect();
  return {
    left: box.left - outer.left,
    top: box.top - outer.top,
    right: box.right - outer.left,
    bottom: box.bottom - outer.top,
  };
}

function sameRect(a: Rect | null, b: Rect | null): boolean {
  if (a === null || b === null) {
    return a === b;
  }
  return a.left === b.left && a.top === b.top && a.right === b.right && a.bottom === b.bottom;
}

/** The live readout of a drag: it reads the store itself, so a pointer move that changes the
 * numbers renders this chip and nothing else of the editor. */
function LiveReadoutLayer({
  store,
  hidden,
  containerRef,
}: {
  store: ValueStore<LiveReadout | null>;
  hidden: boolean;
  containerRef: ReadoutChipProps["containerRef"];
}) {
  const readout = useSyncExternalStore(store.subscribe, store.get);
  if (!readout || !liveReadoutVisible(readout, hidden)) return null;
  return (
    <ReadoutChip
      text={readout.text}
      second={readout.second}
      third={readout.third}
      thirdInvalid={readout.thirdInvalid}
      glyph={readout.glyph}
      x={readout.x}
      y={readout.y}
      containerRef={containerRef}
    />
  );
}

interface ReadoutChipProps {
  text: string;
  /** A muted second line. */
  second?: string;
  /** A third line (the Offset tool's message). */
  third?: string;
  /** The third line in the invalid colour. */
  thirdInvalid?: boolean;
  /** The chain glyph before the text (`specs/0099` UX notes 12.9.4). */
  glyph?: "link" | "unlink";
  /** Canvas-relative CSS pixels, already converted by Rust
   * (`specs/0004-canvas-navigation-and-selection/adrs.md`: "Anything the
   * DOM positions... is returned already converted"). */
  x: number;
  y: number;
  containerRef: React.RefObject<HTMLDivElement | null>;
}

/**
 * The on-canvas numeric readout (`specs/0003-primitive-shapes/
 * specification.md`'s "Live creation feedback": "direct manipulation keeps
 * the number where the maker's eyes already are"; the transform readouts
 * of `specs/0005-object-transform` use the same chip). Measured after each
 * render so it can be kept fully inside the canvas — flipped left or below
 * the pointer near the right and top edges — instead of vanishing there.
 */
function ReadoutChip({ text, second, third, thirdInvalid, glyph, x, y, containerRef }: ReadoutChipProps) {
  const chipRef = useRef<HTMLDivElement>(null);
  const [sizes, setSizes] = useState({
    chip: { width: 0, height: 0 },
    canvas: {
      width: Number.POSITIVE_INFINITY,
      height: Number.POSITIVE_INFINITY,
    },
    bar: null as Rect | null,
  });

  // Both sizes are measured in a layout effect (never read from a ref
  // during render), before the browser paints, so the chip is placed
  // correctly on the frame it first shows.
  useLayoutEffect(() => {
    const chip = chipRef.current;
    const container = containerRef.current;
    if (!chip || !container) {
      return;
    }
    const next = {
      chip: { width: chip.offsetWidth, height: chip.offsetHeight },
      canvas: { width: container.clientWidth, height: container.clientHeight },
      bar: measureBar(container),
    };
    setSizes((previous) =>
      previous.chip.width === next.chip.width &&
      previous.chip.height === next.chip.height &&
      previous.canvas.width === next.canvas.width &&
      previous.canvas.height === next.canvas.height &&
      sameRect(previous.bar, next.bar)
        ? previous
        : next,
    );
  }, [text, second, third, x, y, containerRef]);

  const placement = placeReadout(
    { x, y },
    sizes.chip,
    { width: sizes.canvas.width - PANEL_TAB_CLEAR_PX, height: sizes.canvas.height },
    READOUT_OFFSET_PX,
    sizes.bar ?? undefined,
  );

  return (
    <div
      ref={chipRef}
      aria-hidden="true"
      className="pointer-events-none absolute z-40 whitespace-nowrap rounded-[8px] px-1.5 py-0.5 text-xs tabular-nums"
      style={{
        left: Math.max(placement.left, TOOL_RAIL_CLEAR_PX),
        top: placement.top,
        background: "var(--toolbar-bg)",
        color: "var(--toolbar-icon)",
        // A hairline so the chip reads as its own surface wherever it lands,
        // also over the Select bar, which shares its ground.
        border: "1px solid color-mix(in srgb, var(--toolbar-icon) 25%, transparent)",
      }}
    >
      <div className="flex items-center gap-1">
        {glyph === "link" && <Link {...SMALL_GLYPH} aria-hidden />}
        {glyph === "unlink" && <Unlink {...SMALL_GLYPH} aria-hidden />}
        {text}
      </div>
      {second && <div className="text-muted-foreground">{second}</div>}
      {third && (
        <div style={thirdInvalid ? { color: "var(--field-invalid)" } : undefined}>{third}</div>
      )}
    </div>
  );
}
