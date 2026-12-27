import { useCallback, useEffect, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { operationIdText, type OperationId } from "@/lib/operationsView";
import type { SettingsField, SettingsRole } from "@/lib/operationSettingsView";
import type { PickKind } from "@/lib/picks";

/** What the Settings block reads from the editor: the session and its re-read signal. */
export interface OperationSettingsEditor {
  getSession: () => WasmSession | null;
  sync: () => void;
}

/**
 * The Settings block's commands (`specs/0028-material-test-library` `ux-notes.md` section 8;
 * the session holds every rule, this hook only calls it and re-reads the view). It does not grow
 * `useOperations` or `useEditorSession`.
 */
export interface OperationSettingsApi {
  /** The skip notice of the last pick over several operations, shown 5 s (criterion 27), else `null`. */
  skip: string | null;
  /** Picks material `materialId` for `ids`; an empty id is "Own numbers". Whether anything was written. */
  pick: (ids: OperationId[], materialId: string) => boolean;
  /**
   * Picks material `materialId` (`""`: Own numbers) for every operation of the page and makes it the
   * page's default, one step (`specs/0150` criteria 31, 34). It never sets `skip`: no notice.
   */
  pickAll: (materialId: string) => boolean;
  /** Makes `ids` follow the `pick` of their materials (one step "Use pick"); whether anything was written. */
  usePick: (ids: OperationId[], pick: PickKind) => boolean;
  /** Types `value` into `field` of the `role` set of `id`; the chip text, empty when taken. */
  edit: (id: OperationId, role: SettingsRole, field: SettingsField, value: number) => string;
  /** Reset to material of `id`. */
  reset: (id: OperationId) => boolean;
  /** Types `text` into the Air flow of `id` (empty: the Air pump's default,
   * `specs/qg91-machine-heads` criterion 36); the chip text, empty when taken. */
  airFlow: (id: OperationId, text: string) => string;
  /** Picks output `output` of the machine for `id` (0 is None), one step "Edit output"
   * (`specs/bkdk` S2b-C1); the refusal, empty when taken. */
  machineOutput: (id: OperationId, output: number) => string;
  /** Types `text` into the level of `id`'s analog output; the chip "0 to 100", empty when taken. */
  machineOutputLevel: (id: OperationId, text: string) => string;
}

const SKIP_MS = 5000;

/** The Settings block's API for `editor`. */
export function useOperationSettings(editor: OperationSettingsEditor): OperationSettingsApi {
  const { getSession, sync } = editor;
  const [skip, setSkip] = useState<string | null>(null);

  useEffect(() => {
    if (skip === null) return;
    const timer = window.setTimeout(() => setSkip(null), SKIP_MS);
    return () => window.clearTimeout(timer);
  }, [skip]);

  const pick = useCallback(
    (ids: OperationId[], materialId: string) => {
      const session = getSession();
      if (!session) return false;
      const changed = session.pick_operation_material(JSON.stringify(ids.map(operationIdText)), materialId);
      // The notice is only a skip when several operations were picked for.
      setSkip(ids.length > 1 ? (session.operations_notice() ?? null) : null);
      sync();
      return changed;
    },
    [getSession, sync],
  );
  const pickAll = useCallback(
    (materialId: string) => {
      const session = getSession();
      if (!session) return false;
      const changed = session.pick_all_material(materialId);
      sync();
      return changed;
    },
    [getSession, sync],
  );
  const usePick = useCallback(
    (ids: OperationId[], pick: PickKind) => {
      const session = getSession();
      if (!session) return false;
      const changed = session.pick_operation_pick(JSON.stringify(ids.map(operationIdText)), pick);
      setSkip(ids.length > 1 ? (session.operations_notice() ?? null) : null);
      sync();
      return changed;
    },
    [getSession, sync],
  );
  const edit = useCallback(
    (id: OperationId, role: SettingsRole, field: SettingsField, value: number) => {
      const session = getSession();
      if (!session) return "";
      const chip = session.edit_operation_setting(operationIdText(id), role, field, value);
      sync();
      return chip;
    },
    [getSession, sync],
  );
  const reset = useCallback(
    (id: OperationId) => {
      const session = getSession();
      if (!session) return false;
      const changed = session.reset_operation_to_material(operationIdText(id));
      sync();
      return changed;
    },
    [getSession, sync],
  );

  const airFlow = useCallback(
    (id: OperationId, text: string) => {
      const session = getSession();
      if (!session) return "";
      const chip = session.set_operation_air_flow(operationIdText(id), text);
      sync();
      return chip;
    },
    [getSession, sync],
  );

  const machineOutput = useCallback(
    (id: OperationId, output: number) => {
      const session = getSession();
      if (!session) return "";
      const words = session.set_operation_machine_output(operationIdText(id), output);
      sync();
      return words;
    },
    [getSession, sync],
  );

  const machineOutputLevel = useCallback(
    (id: OperationId, text: string) => {
      const session = getSession();
      if (!session) return "";
      const chip = session.set_operation_machine_output_level(operationIdText(id), text);
      sync();
      return chip;
    },
    [getSession, sync],
  );
  return { skip, pick, pickAll, usePick, edit, reset, airFlow, machineOutput, machineOutputLevel };
}
