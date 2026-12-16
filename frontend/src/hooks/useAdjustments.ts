import { useCallback, useMemo, useState } from "react";

import { useAiSteps } from "@/hooks/useAiSteps";
import { pictureWait } from "@/hooks/useJobTicks";
import { PICTURE_ON_CHANGE as ON, type PictureOnChange } from "@/lib/pictureWait";
import type { AiSteps } from "@/lib/aiSteps";
import type { WasmSession } from "@/lib/editorSession";
import { type AdjustmentsView, decodeAdjustmentsText, type PresetKey, type StepKindKey } from "@/lib/adjustmentsView";
import { decodeOperationId, type OperationId, operationIdText } from "@/lib/operationsView";
import { type AdjustPointer, decodePointerText } from "@/lib/picturesView";

/** How long the notice of Make editable stays (`ux-notes.md` §5; a preset pick says nothing, §4). */
const NOTICE_MS = 3000;

interface EditorHandle {
  getSession: () => WasmSession | null;
  syncRevision: number;
  sync: () => void;
  showHistoryNotice: (text: string, ms?: number, source?: "canvas" | "panel", kind?: "status" | "alert") => void;
}

/** The Adjustments group of the selected picture and its commands (`specs/0135-image-optimisation`
 * criteria 1, 2, 9, 25 to 30, 59). Every rule and every sentence is the session's. */
export interface AdjustmentsApi {
  /** `null` while not exactly one image or image clone is selected. */
  view: AdjustmentsView | null;
  pickPreset: (key: PresetKey) => boolean;
  /** A press in the picture's Dither strip: one step, Preset and Strength kept. */
  setDither: (mode: string) => boolean;
  /** A field commit of the picture's dither; the refusal text, empty when taken. */
  editDitherField: (field: string, value: number) => string;
  /** A typed or clicked Strength; the refusal text, empty when taken. */
  setStrength: (value: number) => string;
  /** The ticks of a drag or a key run: shown, not written. */
  holdStrength: (value: number) => void;
  cancelStrength: () => void;
  addStep: (kind: StepKindKey) => boolean;
  /** A field commit of row `index`; the refusal text, empty when taken. */
  editField: (index: number, key: string, value: number) => string;
  setEnabled: (index: number, on: boolean) => boolean;
  move: (index: number, up: boolean) => boolean;
  /** The Stretch button of Levels row `index`: one step. */
  stretch: (index: number) => boolean;
  /** A drag of row `from` landing at index `to`: one step. */
  moveTo: (from: number, to: number) => boolean;
  remove: (index: number) => boolean;
  /** A click on Curves row `index`'s curve at Input and Output %: a point there, one step. */
  addCurvePoint: (index: number, input: number, output: number) => boolean;
  /** A drag or arrow key of a Curves point to Input and Output %: one step. */
  moveCurvePoint: (index: number, point: number, input: number, output: number) => boolean;
  /** Delete on a Curves point (not an end point). */
  removeCurvePoint: (index: number, point: number) => boolean;
  /** The Straight curve button. */
  straightenCurve: (index: number) => boolean;
  /** Channel preset cell `preset` (0 Luminance to 3 Blue) of Channel mix row `index`. */
  setChannelPreset: (index: number, preset: number) => boolean;
  /** Crop on the canvas of Crop row `index`: the Crop bar opens. */
  openCrop: (index: number) => boolean;
  /** Copy adjustments: held for the session, no step. */
  copyAdjustments: () => boolean;
  /** Paste adjustments: one step "Paste adjustments". */
  pasteAdjustments: () => boolean;
  makeEditable: () => boolean;
  restoreOriginal: () => boolean;
  /** Own on a clone's override row: a full copy of the original's adjustments, one step. */
  ownAdjustments: () => boolean;
  followOriginal: () => boolean;
  /** The AI steps' Run, download and stored results (slice 3). */
  ai: AiSteps;
  /** The Style tab's read-only pointer (`specs/cb8k` criterion 37); `null` while absent. */
  pointer: AdjustPointer | null;
  /** A press on picture row `index` of the unfolded Image row `op`: opens it (and selects its
   * placement) or folds it (`specs/cb8k` criteria 33, 34). */
  setPictureRowOpen: (op: OperationId, index: number, open: boolean) => boolean;
  /** The pointer's "Show on laser page" / "Show in Operations" (criterion 37): the operation
   * whose row the host brings into view, `null` when it went nowhere. */
  showInOperations: () => OperationId | null;
}

/**
 * The open picture's Adjustments group (`specs/cb8k` slice 4: on the Image row of the laser page)
 * and the Style tab's pointer: its view (`adjustments_view_json`, re-read after every
 * sync) and its commands. It is the only caller of these bindings and does not grow
 * `useEditorSession`; the one notice of an edit goes to the canvas notice slot.
 */
export function useAdjustments(editor: EditorHandle): AdjustmentsApi {
  const { getSession, syncRevision, sync, showHistoryNotice } = editor;
  const [local, setLocal] = useState(0);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const view = useMemo(() => decodeAdjustmentsText(getSession()?.adjustments_view_json() ?? ""), [getSession, syncRevision, local]);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const pointer = useMemo(() => decodePointerText(getSession()?.adjust_pointer_view_json() ?? ""), [getSession, syncRevision, local]);
  const ai = useAiSteps(getSession, sync, view !== null);

  // `picture`: "wait" for a changed value, its picture recomputed 1000 ms after the last one;
  // "now" at once; "keep" for a command that changes no picture (`specs/cb8k-image-sharpen`
  // criterion 30, plan P14).
  const act = useCallback(
    <T,>(none: T, run: (session: WasmSession) => T, picture: PictureOnChange): T => {
      const session = getSession();
      if (!session) return none;
      if (picture === "wait") pictureWait.defer();
      else if (picture === "now") pictureWait.now();
      const result = run(session);
      const notice = session.take_adjust_notice();
      if (notice !== "") showHistoryNotice(notice, NOTICE_MS, "canvas", "status");
      setLocal((n) => n + 1);
      sync();
      return result;
    },
    [getSession, showHistoryNotice, sync],
  );

  return useMemo(
    () => ({
      view,
      pickPreset: (key) => act(false, (s) => s.pick_adjust_preset(key), ON.pickPreset),
      setDither: (mode) => act(false, (s) => s.set_picture_dither(mode), ON.setDither),
      editDitherField: (field, value) => act("", (s) => s.edit_picture_dither_field(field, value), ON.editDitherField),
      setStrength: (value) => act("", (s) => s.set_adjust_strength(value), ON.setStrength),
      holdStrength: (value) => act(undefined, (s) => s.hold_adjust_strength(value), ON.holdStrength),
      cancelStrength: () => act(undefined, (s) => s.cancel_adjust_strength(), ON.cancelStrength),
      addStep: (kind) => act(false, (s) => s.add_adjust_step(kind), ON.addStep),
      editField: (index, key, value) => act("", (s) => s.edit_adjust_field(index, key, value), ON.editField),
      setEnabled: (index, on) => act(false, (s) => s.set_adjust_step_enabled(index, on), ON.setEnabled),
      move: (index, up) => act(false, (s) => s.move_adjust_step(index, up), ON.move),
      moveTo: (from, to) => act(false, (s) => s.move_adjust_step_to(from, to), ON.moveTo),
      stretch: (index) => act(false, (s) => s.stretch_adjust_levels(index), ON.stretch),
      remove: (index) => act(false, (s) => s.remove_adjust_step(index), ON.remove),
      addCurvePoint: (index, input, output) => act(false, (s) => s.add_adjust_curve_point(index, input, output), ON.addCurvePoint),
      moveCurvePoint: (index, point, input, output) =>
        act(false, (s) => s.move_adjust_curve_point(index, point, input, output), ON.moveCurvePoint),
      removeCurvePoint: (index, point) => act(false, (s) => s.remove_adjust_curve_point(index, point), ON.removeCurvePoint),
      straightenCurve: (index) => act(false, (s) => s.straighten_adjust_curve(index), ON.straightenCurve),
      setChannelPreset: (index, preset) => act(false, (s) => s.set_adjust_channel_preset(index, preset), ON.setChannelPreset),
      openCrop: (index) => act(false, (s) => s.open_crop_bar(index), ON.openCrop),
      copyAdjustments: () => act(false, (s) => s.copy_adjustments(), ON.copyAdjustments),
      pasteAdjustments: () => act(false, (s) => s.paste_adjustments(), ON.pasteAdjustments),
      makeEditable: () => act(false, (s) => s.make_adjust_editable(), ON.makeEditable),
      restoreOriginal: () => act(false, (s) => s.restore_original_adjustments(), ON.restoreOriginal),
      ownAdjustments: () => act(false, (s) => s.own_adjustments(), ON.ownAdjustments),
      followOriginal: () => act(false, (s) => s.follow_original_adjustments(), ON.followOriginal),
      ai,
      pointer,
      setPictureRowOpen: (op, index, open) =>
        act(false, (s) => s.set_picture_row_open(operationIdText(op), index, open), ON.setPictureRowOpen),
      showInOperations: () => decodeOperationId(act("", (s) => s.show_picture_in_operations(), ON.showInOperations)),
    }),
    [view, pointer, act, ai],
  );
}
