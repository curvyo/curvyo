// The Pen strip (`specs/0158-pen-display` slice 2b criterion 3, slice 3 criterion 25, slice 4
// criterion 30, slice 5, UX 10.3, 12.2, 13.1 and 14.1, design system "Pen strip"): with the Pencil, brush first,
// row 1 the layer pick, Brush and what it uses (Profile, Nib angle, Max, Edit selected path or
// Blob), the slice-1 "No pen pressure" state and the expander; row 2 Smoothing and Stabiliser,
// Simulate pressure, Min and Curve; all at 48 px. With Shapes the Round strip with Hold in the Brush's
// place. With the Eraser only Erase Object | Segment; with
// Node the Node bar's pen subset; with Select nothing.
import { Activity, Gauge, PenLine } from "lucide-react";
import { type ReactNode, useId, useState, useSyncExternalStore } from "react";

import { TraceField } from "@/components/TraceField";
import { HandwritingActions } from "@/components/HandwritingControls";
import type { HandwritingControls } from "@/hooks/useHandwriting";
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
  MIN_RANGE,
  PENCIL_DEFAULTS,
  type PressureCurveName,
  pencilSettings,
  setPencilSettings,
  subscribePencilSettings,
  withMax,
  withMin,
} from "@/lib/pencilSettings";
import { changedRow2, dimReasons, shownControls } from "@/lib/pencilBar";
import { BlobToggle, BrushChoice, HoldField, NibAngleField, ProfileChoice } from "@/components/PencilBrushControls";
import { ExpandButton } from "@/components/TextBar";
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

const MIN_PARAM: TraceParam = { ...MAX_PARAM, label: "Min", min: MIN_RANGE[0], max: MIN_RANGE[1], default: PENCIL_DEFAULTS.min };

const PEN_CURVES: readonly { value: PressureCurveName; label: string; tooltip: string; icon: string; width: number }[] = [
  { value: "soft", label: "Soft", tooltip: "Soft: light pressure already widens the line", icon: "Soft", width: 72 },
  { value: "linear", label: "Linear", tooltip: "Linear: width in proportion to pressure", icon: "Linear", width: 72 },
  { value: "firm", label: "Firm", tooltip: "Firm: it takes firm pressure to widen the line", icon: "Firm", width: 72 },
];

/** A control the current Profile or the missing pressure makes ineffective (UX notes 13.3). */
function Dim({ reason, children }: { reason: string | null; children: ReactNode }) {
  return (
    <Tooltip side="bottom" content={reason ?? undefined}>
      <div aria-disabled={reason ? true : undefined} aria-description={reason ?? undefined} className={reason ? "opacity-40" : undefined}>
        {children}
      </div>
    </Tooltip>
  );
}

function Divider() {
  return (
    <span aria-hidden className="mx-3 h-5 w-px" style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }} />
  );
}

/** The strip for `tool`; `node` is the Node bar's pen subset, shown with the Node tool. */
export function PenStrip({ editor, tool, node, handwriting }: {
  editor: EditorSession;
  tool: PenTool;
  node: ReactNode;
  handwriting?: HandwritingControls;
}) {
  const settings = useSyncExternalStore(subscribePencilSettings, pencilSettings);
  // Row 2 is not stored (Frage 413 A): closed when the pen window opens, kept while it is open and
  // across tools (UX notes 13.1).
  const [row2Open, setRow2Open] = useState(false);
  const row2Id = useId();
  if (tool === "select") return null;
  if (tool === "node") return <>{node}</>;
  const session = editor.getSession();
  const rows = readPenLayers(session?.pen_layers_json() ?? "[]");
  const back = () => editor.containerRef.current?.focus();
  if (tool === "handwriting" && handwriting) {
    // Layer, Pause, Convert and "Experimental", no row 2 (UX notes 15.2).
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
        <HandwritingActions
          pause={handwriting.pause}
          hasInk={handwriting.hasInk}
          tall
          pen
          onPause={handwriting.setPause}
          onConvert={handwriting.convert}
          onReturnFocus={back}
        />
      </div>
    );
  }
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
  // The Shapes tool draws Round whatever the Pencil's brush is; its strip has Hold instead of the
  // Brush (slice 5, UX notes 14.1).
  const shapes = tool === "shapes";
  const drawn = shapes ? { ...settings, brush: "round" as const } : settings;
  const shown = shownControls(drawn);
  const dims = dimReasons(drawn);
  return (
    <div
      className="pointer-events-auto flex min-w-0 shrink flex-col rounded-lg px-1 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
    >
      <div role="toolbar" aria-label="Pen options" className="flex h-14 min-w-0 flex-wrap items-center">
        <PenLayerPick
          rows={rows}
          onPick={(id) => {
            editor.getSession()?.set_pen_layer(JSON.stringify(id));
            editor.sync();
          }}
        />
        <Divider />
        {shapes ? (
          <HoldField settings={settings} tall onReturnFocus={back} />
        ) : (
          <BrushChoice settings={settings} tall onReturnFocus={back} />
        )}
        {shown.profile ? (
          <>
            <Divider />
            <ProfileChoice settings={settings} tall onReturnFocus={back} />
          </>
        ) : null}
        <Divider />
        {shown.nibAngle ? (
          <div className="mr-1">
            <NibAngleField settings={settings} tall onReturnFocus={back} />
          </div>
        ) : null}
        <Dim reason={dims.max}>
          <TraceField
            param={MAX_PARAM}
            name="Maximum width"
            tall
            value={settings.max}
            onValue={(value) => dims.max || setPencilSettings(withMax(pencilSettings(), value))}
            onEndDrag={() => undefined}
            onCreate={() => undefined}
            onReturnFocus={back}
          />
        </Dim>
        <Divider />
        <div className="flex h-12 items-center">
          {shown.editSelected ? (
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
          ) : null}
          {shown.blob ? <BlobToggle settings={settings} tall onReturnFocus={back} /> : null}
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
        <span className="ml-1">
          <ExpandButton
            open={row2Open}
            onToggle={() => setRow2Open(!row2Open)}
            controls={row2Id}
            labels={{ closed: "More pen options", open: "Fewer pen options" }}
            changed={row2Open ? null : changedRow2(settings, false)}
            onReturnFocus={back}
            className="size-12!"
          />
        </span>
      </div>
      {row2Open ? (
        <div id={row2Id} role="toolbar" aria-label="More pen options" className="flex h-14 min-w-0 flex-wrap items-center">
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
          <Dim reason={dims.simulate}>
            <ToggleButton
              icon={Gauge}
              look="bar"
              label="Simulate pressure"
              tooltip="Simulate pressure: a slower stroke draws wider, for a mouse or a pen without pressure"
              pressed={settings.simulate}
              onPressedChange={(on) => dims.simulate || setPencilSettings({ ...pencilSettings(), simulate: on })}
              onReturnFocus={back}
              className="h-12! pointer-coarse:h-12!"
            />
          </Dim>
          <Divider />
          <Dim reason={dims.min}>
            <TraceField
              param={MIN_PARAM}
              name="Minimum width"
              tall
              value={settings.min}
              onValue={(value) => dims.min || setPencilSettings(withMin(pencilSettings(), value))}
              onEndDrag={() => undefined}
              onCreate={() => undefined}
              onReturnFocus={back}
            />
          </Dim>
          <div className="ml-1">
            <Dim reason={dims.curve}>
              <ToggleGroup
                label="Pressure curve"
                options={PEN_CURVES}
                value={settings.curve}
                onChange={(curve) => dims.curve || setPencilSettings({ ...pencilSettings(), curve })}
                itemWidth={72}
                itemHeight={48}
                bar
                tooltipSide="bottom"
                onReturnFocus={back}
              />
            </Dim>
          </div>
        </div>
      ) : null}
    </div>
  );
}
