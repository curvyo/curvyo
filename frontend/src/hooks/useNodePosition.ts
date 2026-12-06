import { useCallback, useMemo, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";

/** What the X and Y fields of the Node bar show (`0172` criteria 81, 82). */
export interface NodePositionView {
  enabled: boolean;
  x: string;
  y: string;
  /** How many selected nodes the fields stand for. */
  count: number;
  /** "mm", "cm" or "in". */
  unit: string;
}

const DIMMED: NodePositionView = { enabled: false, x: "", y: "", count: 0, unit: "mm" };

export interface NodePositionApi {
  view: NodePositionView;
  /** Types `text` into the axis; the session's answer: "committed", "unchanged", "invalid:number",
   * "invalid:far" or "refused". */
  commit: (axis: "x" | "y", text: string) => string;
  /** Bumps when Enter on the canvas asks for the focus to go to X. */
  focusSeq: number;
  requestFocus: () => void;
}

/** The X and Y state of the Node bar, read again with every session sync. */
export function useNodePosition(getSession: () => WasmSession | null, onChange: () => void, syncRevision: number): NodePositionApi {
  const [focusSeq, setFocusSeq] = useState(0);
  const view = useMemo((): NodePositionView => {
    void syncRevision;
    const session = getSession();
    if (!session) return DIMMED;
    const state = session.node_position_state();
    const next = { enabled: state.enabled, x: state.x, y: state.y, count: state.count, unit: session.display_unit() };
    state.free();
    return next;
  }, [getSession, syncRevision]);
  const commit = useCallback(
    (axis: "x" | "y", text: string): string => {
      const result = getSession()?.node_position_set(axis, text) ?? "refused";
      onChange();
      return result;
    },
    [getSession, onChange],
  );
  const requestFocus = useCallback(() => setFocusSeq((seq) => seq + 1), []);
  return { view, commit, focusSeq, requestFocus };
}
