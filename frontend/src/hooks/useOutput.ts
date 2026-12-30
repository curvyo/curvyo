import { useCallback, useMemo } from "react";

import { useJobExport, type JobExportEditor } from "@/hooks/useJobExport";
import { useJobTicks } from "@/hooks/useJobTicks";
import { useSendJob, type SendApi } from "@/hooks/useSendJob";
import type { WasmSession } from "@/lib/editorSession";
import { operationIdText, type OperationId } from "@/lib/operationsView";
import { type AnchorKey, decodeOutputGroupText, type OutputGroup, type StartValue } from "@/lib/outputView";

/** What the output group reads from the editor. */
export interface OutputEditor extends JobExportEditor {
  syncRevision: number;
}

/**
 * The output group's state and commands (`specs/0029-laser-job-preview-and-output` UX notes 6.3;
 * the session holds every rule, this hook only calls it and re-reads the view): the decoded group
 * of the active laser page, the Start and fixture material picks, the check buttons' selection and
 * Export job file. It does not grow `useEditorSession`.
 */
export interface OutputApi {
  /** The group of the active laser page; `null` on any other page. */
  view: OutputGroup | null;
  /** The fixture jobs' material, `""` removes the pick. */
  setFixtureMaterial: (id: string) => boolean;
  /** The Start pick: one step "Start: <option>". */
  setStart: (value: StartValue) => boolean;
  /** The option `index` of the Start point pick (`specs/0140` LP20). */
  setStartPoint: (index: number) => boolean;
  /** Presses the anchor, or releases it with `""` (LP21). */
  setAnchor: (key: AnchorKey | "") => boolean;
  /** The work offset the controller reported, in machine mm (`adrs.md` P3). */
  setWorkOffset: (x: number, y: number) => boolean;
  /** The typed User origin pair (`specs/0118` W43): one step; whether it changed. */
  setUserOrigin: (x: number, y: number) => boolean;
  typeUserOrigin: (x: number, y: number) => boolean;
  /** The page's points (`specs/0140-laser-positioning` LP12): each one step; the empty text or the cause. */
  addPagePoint: (name: string, x: number, y: number) => string;
  /** Store position on the page list: "Point <n>" at the head's work position; whether it stored. */
  storePagePoint: (x: number, y: number) => boolean;
  renamePagePoint: (index: number, name: string) => string;
  setPagePointHere: (index: number, x: number, y: number) => boolean;
  deletePagePoint: (index: number) => boolean;
  /** The eye of a page point: its cross on the canvas; session state, no step. */
  setPagePointShown: (index: number, on: boolean) => boolean;
  /** The Reference marks switch of a laser or CNC page (`specs/x0k2-continue-job` criteria 35, 39): one step
   * "Reference marks on" or "Reference marks off"; whether it changed. */
  setReferenceMarks: (on: boolean) => boolean;
  /** A check's count: selects these items on the canvas. */
  selectItems: (ids: OperationId[]) => boolean;
  /** A check's acting button (`specs/qg91-machine-heads` criteria 19, 20): Scale power of one
   * operation, or Scale all; one step. Whether it changed. */
  scalePower: (operations: OperationId[], all: boolean) => boolean;
  /** `0160` criterion 189: the stitch-font texts no operation holds go to a Lettering. */
  addLettering: () => boolean;
  /** The total's "M items": selects the running items (`specs/0101` criterion 17). */
  selectRunning: () => boolean;
  /** The Route toggle in the label of laser page `page`. */
  toggleRoute: (page: string) => boolean;
  /** A CNC page's Group by tool (`specs/0161` criterion 73): one step; whether it changed. */
  setGroupByTool: (on: boolean) => boolean;
  /** A CNC page's Raise over fixtures (`specs/3q0n` S15-C7): one step; whether it changed. */
  setRaiseOver: (on: boolean) => boolean;
  /** Moves a CNC page's tool `id` to place `to` of its Tool order (criterion 74): one step. */
  moveTool: (id: string, to: number) => boolean;
  /** A CNC map warning's line (`specs/0161` criterion 110): the Toolpath view and Material on,
   * the slider at move `index`. Session state, no step. */
  showMove: (index: number) => boolean;
  /** An embroidery page's Trim over (`specs/0160` criterion 111): the field message, empty when it took. */
  setTrimOver: (text: string) => string;
  /** Export job file. */
  exportJob: () => Promise<void>;
  /** Send to machine and the connector's state (`specs/0125`). */
  send: SendApi;
  /** The editor's session, for the Frame row's page API (`specs/0118` 2b). */
  session: { get: () => WasmSession | null; sync: () => void };
}

/** The output group's API for `editor`; `projectFile` names the project for the file name. */
export function useOutput(
  editor: OutputEditor,
  projectFile: () => string | null,
  onError: (message: string, title: string) => void,
): OutputApi {
  const { getSession, sync, syncRevision } = editor;
  useJobTicks(getSession, sync, syncRevision);
  const view = useMemo(() => {
    void syncRevision; // The session's state changed: read the view again.
    const session = getSession();
    return session ? decodeOutputGroupText(session.output_group_json()) : null;
  }, [getSession, syncRevision]);
  const run = useCallback(
    (call: (session: WasmSession) => boolean): boolean => {
      const session = getSession();
      if (!session) return false;
      const result = call(session);
      sync();
      return result;
    },
    [getSession, sync],
  );
  const setFixtureMaterial = useCallback((id: string) => run((s) => s.set_fixture_material(id)), [run]);
  const setStart = useCallback((value: StartValue) => run((s) => s.set_start(value)), [run]);
  const setStartPoint = useCallback((index: number) => run((s) => s.set_start_point(index)), [run]);
  const setAnchor = useCallback((key: AnchorKey | "") => run((s) => s.set_anchor(key)), [run]);
  const setWorkOffset = useCallback((x: number, y: number) => run((s) => s.set_work_offset(x, y)), [run]);
  const setUserOrigin = useCallback((x: number, y: number) => run((s) => s.set_user_origin(x, y)), [run]);
  const typeUserOrigin = useCallback((x: number, y: number) => run((s) => s.type_user_origin(x, y)), [run]);
  const text = useCallback(
    (call: (session: WasmSession) => string): string => {
      const session = getSession();
      if (!session) return "";
      const answer = call(session);
      sync();
      return answer;
    },
    [getSession, sync],
  );
  const addPagePoint = useCallback((name: string, x: number, y: number) => text((s) => s.add_page_point(name, x, y)), [text]);
  const renamePagePoint = useCallback((index: number, name: string) => text((s) => s.rename_page_point(index, name)), [text]);
  const storePagePoint = useCallback((x: number, y: number) => run((s) => s.store_page_point(x, y)), [run]);
  const setPagePointHere = useCallback((index: number, x: number, y: number) => run((s) => s.set_page_point_here(index, x, y)), [run]);
  const deletePagePoint = useCallback((index: number) => run((s) => s.delete_page_point(index)), [run]);
  const setPagePointShown = useCallback((index: number, on: boolean) => run((s) => s.set_page_point_shown(index, on)), [run]);
  const setReferenceMarks = useCallback((on: boolean) => run((s) => s.set_reference_marks(on)), [run]);
  const selectItems = useCallback(
    (ids: OperationId[]) => run((s) => s.select_output_items(JSON.stringify(ids.map(operationIdText)))),
    [run],
  );
  const scalePower = useCallback(
    (operations: OperationId[], all: boolean) =>
      run((s) => (all ? s.scale_all_operation_power() : operations.length > 0 && s.scale_operation_power(operationIdText(operations[0])))),
    [run],
  );
  const addLettering = useCallback(() => run((s) => s.add_lettering()), [run]);
  const selectRunning = useCallback(() => run((s) => s.select_operation_items("running")), [run]);
  const toggleRoute = useCallback((page: string) => run((s) => s.toggle_toolpath_view(page)), [run]);
  const setGroupByTool = useCallback((on: boolean) => run((s) => s.set_cnc_group_by_tool(on)), [run]);
  const setRaiseOver = useCallback((on: boolean) => run((s) => s.set_cnc_raise_over_fixtures(on)), [run]);
  const moveTool = useCallback((id: string, to: number) => run((s) => s.move_cnc_tool(id, to)), [run]);
  const showMove = useCallback((index: number) => run((s) => s.cnc_show_move(index)), [run]);
  const setTrimOver = useCallback(
    (text: string): string => {
      const session = getSession();
      if (!session) return "";
      const message = session.set_embroidery_trim_over(text);
      sync();
      return message;
    },
    [getSession, sync],
  );
  const exportJob = useJobExport(editor, projectFile, onError);
  const send = useSendJob(editor);
  const session = useMemo(() => ({ get: getSession, sync }), [getSession, sync]);
  return {
    view,
    setFixtureMaterial,
    setStart,
    setStartPoint,
    setAnchor,
    setWorkOffset,
    setUserOrigin,
    typeUserOrigin,
    addPagePoint,
    storePagePoint,
    renamePagePoint,
    setPagePointHere,
    deletePagePoint,
    setPagePointShown,
    setReferenceMarks,
    selectItems,
    scalePower,
    addLettering,
    selectRunning,
    toggleRoute,
    setGroupByTool,
    setRaiseOver,
    moveTool,
    showMove,
    setTrimOver,
    exportJob,
    send,
    session,
  };
}
