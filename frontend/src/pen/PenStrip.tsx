// The Pen strip (`specs/0158-pen-display` slice 2b criterion 3, slice 3 criterion 25, UX 10.3 and
// 12.2, design system "Pen strip"): with the Pencil the layer pick, Max width, Smoothing and
// Stabiliser, Edit selected path and the slice-1 "No pen pressure" state, at 48 px; with the Eraser
// only Erase Object | Segment; with Node the Node bar's pen subset; with Select nothing.
import { Activity, PenLine } from "lucide-react";
import { type ReactNode, useSyncExternalStore } from "react";

import { TraceField } from "@/components/TraceField";
import { Button } from "@/components/ui/button";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { EditorSession } from "@/hooks/useEditorSession";
import { SMOOTHING_PARAM } from "@/lib/penModes";
import { EDIT_SELECTED_TOOLTIP, ERASE_MODES, STABILISER_PARAM, STABILISER_TOOLTIP } from "@/lib/pencilControls";
import { openPenProbe } from "@/lib/penProbeStore";
import {
  MAX_RANGE,
  PENCIL_DEFAULTS,
  pencilSettings,
  setPencilSettings,
  subscribePencilSettings,
  withMax,
} from "@/lib/pencilSettings";
import type { TraceParam } from "@/lib/traceText";
import { PenLayerPick } from "@/pen/PenLayerPick";
import { type PenTool, readPenLayers } from "@/pen/penLayout";

const MAX_PARAM: TraceParam = {
  name: "tolerance",
  label: "Max",
  kind: "length",
  unit: "mm",
  min: MAX_RANGE[0],
  max: MAX_RANGE[1],
  default: PENCIL_DEFAULTS.max,
  step: 0.1,
  big_step: 1,
  fine_step: 0.01,
  group: "pencil",
  advanced: false,
  choices: [],
};

function Divider() {
  return (
    <span aria-hidden className="mx-3 h-5 w-px" style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }} />
  );
}

/** The strip for `tool`; `node` is the Node bar's pen subset, shown with the Node tool. */
export function PenStrip({ editor, tool, node }: { editor: EditorSession; tool: PenTool; node: ReactNode }) {
  const settings = useSyncExternalStore(subscribePencilSettings, pencilSettings);
  if (tool === "select") return null;
  if (tool === "node") return <>{node}</>;
  const session = editor.getSession();
  const rows = readPenLayers(session?.pen_layers_json() ?? "[]");
  const back = () => editor.containerRef.current?.focus();
  if (tool === "eraser") {
    return (
      <div
        role="toolbar"
        aria-label="Pen options"
        className="pointer-events-auto flex h-14 min-w-0 shrink items-center rounded-lg px-1 text-sm"
        style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      >
        <ToggleGroup
          label="Erase"
          options={ERASE_MODES.map((mode) => ({ ...mode, width: 96 }))}
          value={settings.eraseSegment ? "segment" : "object"}
          onChange={(mode) => setPencilSettings({ ...pencilSettings(), eraseSegment: mode === "segment" })}
          itemWidth={96}
          itemHeight={48}
          bar
          tooltipSide="bottom"
          onReturnFocus={back}
        />
      </div>
    );
  }
  return (
    <div
      role="toolbar"
      aria-label="Pen options"
      className="pointer-events-auto flex h-14 min-w-0 shrink items-center rounded-lg px-1 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
    >
      <PenLayerPick
        rows={rows}
        onPick={(id) => {
          editor.getSession()?.set_pen_layer(JSON.stringify(id));
          editor.sync();
        }}
      />
      <Divider />
      <TraceField
        param={MAX_PARAM}
        name="Maximum width"
        tall
        value={settings.max}
        onValue={(value) => setPencilSettings(withMax(pencilSettings(), value))}
        onEndDrag={() => undefined}
        onCreate={() => undefined}
        onReturnFocus={back}
      />
      <Divider />
      <TraceField
        param={SMOOTHING_PARAM}
        name="Pencil smoothing"
        tall
        value={settings.smoothing}
        onValue={(value) => setPencilSettings({ ...pencilSettings(), smoothing: value })}
        onEndDrag={() => undefined}
        onCreate={() => undefined}
        onReturnFocus={back}
      />
      <Tooltip side="bottom" content={STABILISER_TOOLTIP}>
        <div className="ml-1">
        <TraceField
          param={STABILISER_PARAM}
          name="Pencil stabiliser"
          tall
          value={settings.stabiliser}
          onValue={(value) => setPencilSettings({ ...pencilSettings(), stabiliser: value })}
          onEndDrag={() => undefined}
          onCreate={() => undefined}
          onReturnFocus={back}
        />
        </div>
      </Tooltip>
      <Divider />
      <div className="flex h-12 items-center">
        <ToggleButton
          icon={PenLine}
          look="bar"
          label="Edit selected path"
          tooltip={EDIT_SELECTED_TOOLTIP}
          pressed={settings.editSelected}
          onPressedChange={(on) => setPencilSettings({ ...pencilSettings(), editSelected: on })}
          onReturnFocus={back}
          className="h-12! pointer-coarse:h-12!"
        />
      </div>
      {settings.penSeen && settings.noPressure ? (
        <>
          <Divider />
          <span role="status" className="text-sm whitespace-nowrap text-[var(--panel-muted-fg)]">
            No pen pressure
          </span>
          <Button size="bar" icon={Activity} onClick={openPenProbe} className="ml-2 h-12! pointer-coarse:h-12!">
            Pen probe...
          </Button>
        </>
      ) : null}
    </div>
  );
}
