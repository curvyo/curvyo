import { useId, useRef, useState, useSyncExternalStore } from "react";

import { TraceField } from "@/components/TraceField";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { EditorSession } from "@/hooks/useEditorSession";
import { SMOOTHING_PARAM } from "@/lib/penModes";
import { openPenProbe } from "@/lib/penProbeStore";
import {
  MAX_RANGE,
  MIN_RANGE,
  PENCIL_DEFAULTS,
  type PencilSettingsState,
  type PressureCurveName,
  pencilSettings,
  setPencilSettings,
  subscribePencilSettings,
  withMax,
  withMin,
} from "@/lib/pencilSettings";
import {
  type DimReasons,
  MAX_TOOLTIP,
  changedRow2,
  dimReasons,
  readPencilRow2,
  shownControls,
  writePencilRow2,
} from "@/lib/pencilBar";
import {
  BlobToggle,
  BrushChoice,
  HoldField,
  NibAngleField,
  ProfileChoice,
  ShapeModeToggle,
} from "@/components/PencilBrushControls";
import { EDIT_SELECTED_TOOLTIP, ERASE_MODES, STABILISER_PARAM, STABILISER_TOOLTIP } from "@/lib/pencilControls";
import type { TraceParam } from "@/lib/traceText";
import { Button } from "@/components/ui/button";
import { Activity, Eraser, Gauge, PenLine } from "lucide-react";
import { ToggleButton } from "@/components/ui/toggle-button";
import { BarGroup, ExpandButton, TextRow2 } from "@/components/TextBar";
import { useRowStarts } from "@/components/SelectToolbar";
import { BAR_ROW_CLASS } from "@/lib/barLayout";
import { Tooltip } from "@/components/ui/tooltip";

/** The two width fields: mm, two decimals, arrows 0.1 (Shift 1, Ctrl 0.01). */
function widthParam(label: string, [min, max]: readonly [number, number], fallback: number): TraceParam {
  return {
    name: "tolerance",
    label,
    kind: "length",
    unit: "mm",
    min,
    max,
    default: fallback,
    step: 0.1,
    big_step: 1,
    fine_step: 0.01,
    group: "pencil",
    advanced: false,
    choices: [],
  };
}

const MIN_PARAM = widthParam("Min", MIN_RANGE, PENCIL_DEFAULTS.min);
const MAX_PARAM = widthParam("Max", MAX_RANGE, PENCIL_DEFAULTS.max);
const CURVES: readonly { value: PressureCurveName; label: string; tooltip: string; icon: string; width: number }[] = [
  { value: "soft", label: "Soft", tooltip: "Soft: light pressure already widens the line", icon: "Soft", width: 52 },
  { value: "linear", label: "Linear", tooltip: "Linear: width in proportion to pressure", icon: "Linear", width: 52 },
  { value: "firm", label: "Firm", tooltip: "Firm: it takes firm pressure to widen the line", icon: "Firm", width: 52 },
];

/** One group of the bar: the shared bar group (divider only between two groups on one row). */
function Group({ children, divider = true }: { children: React.ReactNode; divider?: boolean }) {
  return (
    <BarGroup divider={divider} className="flex h-9 items-center gap-1">
      {children}
    </BarGroup>
  );
}

/** A control the current Profile or the missing pressure makes ineffective: 40 %, `aria-disabled`,
 * focusable, the reason as its tooltip line and description (UX notes 13.3). */
function Dim({ reason, children }: { reason: string | null; children: React.ReactNode }) {
  return (
    <Tooltip side="bottom" content={reason ?? undefined}>
      <div aria-disabled={reason ? true : undefined} aria-description={reason ?? undefined} className={reason ? "opacity-40" : undefined}>
        {children}
      </div>
    </Tooltip>
  );
}

/** The Pencil bar (`specs/0158-pen-display` slices 1, 3, 4; UX notes §2, 12.1, 13.1; design-system
 * row "Pencil bar"), brush first: row 1 holds what you draw with (Brush, then what that brush uses:
 * Profile, Nib angle, Max, Edit selected path or Blob) and the "No pen pressure" state; row 2, behind
 * the expander, how the hand is read (Smoothing, Stabiliser, Simulate pressure, Min, Curve) and
 * Erase. Hidden controls keep their values. The values live for the app run (`lib/pencilSettings`);
 * the session takes them at the next stroke. */
export function PencilBar({ editor }: { editor: EditorSession }) {
  const settings = useSyncExternalStore(subscribePencilSettings, pencilSettings);
  const [row2Open, setRow2Open] = useState(readPencilRow2);
  const rowRef = useRef<HTMLDivElement>(null);
  useRowStarts(rowRef);
  const row2Id = useId();
  const shown = shownControls(settings);
  const dims = dimReasons(settings);
  const back = () => editor.containerRef.current?.focus();
  const expander = (
    <ExpandButton
      open={row2Open}
      onToggle={() => {
        writePencilRow2(!row2Open);
        setRow2Open(!row2Open);
      }}
      controls={row2Id}
      labels={{ closed: "More pencil options", open: "Fewer pencil options" }}
      changed={row2Open ? null : changedRow2(settings, true)}
      onReturnFocus={back}
    />
  );
  const state =
    settings.penSeen && settings.noPressure ? (
      <>
        <span role="status" className="text-sm whitespace-nowrap text-[var(--panel-muted-fg)]">
          No pen pressure
        </span>
        <Button size="bar" icon={Activity} onClick={openPenProbe} className="ml-2">
          Pen probe…
        </Button>
      </>
    ) : null;
  // The expander ends the last group of row 1, so it never wraps onto a line of its own.
  const groups: React.ReactNode[][] = [[<BrushChoice key="brush" settings={settings} onReturnFocus={back} />]];
  if (shown.profile) groups.push([<ProfileChoice key="profile" settings={settings} onReturnFocus={back} />]);
  groups.push([
    shown.nibAngle ? <NibAngleField key="angle" settings={settings} onReturnFocus={back} /> : null,
    <Dim key="max" reason={dims.max}>
      <Tooltip side="bottom" content={dims.max ? undefined : MAX_TOOLTIP}>
        <div>
          <TraceField
            param={MAX_PARAM}
            name="Maximum width"
            width={112}
            value={settings.max}
            onValue={(value) => dims.max || setPencilSettings(withMax(pencilSettings(), value))}
            onEndDrag={() => undefined}
            onCreate={() => undefined}
            onReturnFocus={back}
          />
        </div>
      </Tooltip>
    </Dim>,
  ]);
  if (shown.editSelected) {
    groups.push([
      <ToggleButton key="edit" icon={PenLine} look="bar"
        label="Edit selected path"
        tooltip={EDIT_SELECTED_TOOLTIP}
        pressed={settings.editSelected}
        onPressedChange={(on) => setPencilSettings({ ...pencilSettings(), editSelected: on })}
        onReturnFocus={back}
      />,
    ]);
  }
  // Shape mode and Hold are Round's, like the Profile (slice 5 criterion 15).
  if (shown.profile) {
    groups.push([
      <ShapeModeToggle key="shape" settings={settings} onReturnFocus={back} />,
      <HoldField key="hold" settings={settings} onReturnFocus={back} />,
    ]);
  }
  if (shown.blob) groups.push([<BlobToggle key="blob" settings={settings} onReturnFocus={back} />]);
  if (state) groups.push([state]);
  groups[groups.length - 1].push(<span key="expand" className="ml-1">{expander}</span>);
  return (
    <div
      className="pointer-events-auto flex max-w-full min-w-0 shrink flex-col rounded-[8px] px-2 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
    >
      <div ref={rowRef} role="toolbar" aria-label="Pencil options" className={BAR_ROW_CLASS}>
        {groups.map((children, index) => (
          <Group key={index} divider={index > 0}>
            {children}
          </Group>
        ))}
      </div>
      {row2Open ? (
        <TextRow2 id={row2Id} role="toolbar" label="More pencil options" wide>
          <PencilRow2 settings={settings} dims={dims} onReturnFocus={back} />
        </TextRow2>
      ) : null}
    </div>
  );
}

/** Row 2: Smoothing and Stabiliser, Simulate pressure, Min and Curve, Erase (UX notes 13.1). */
function PencilRow2({
  settings,
  dims,
  onReturnFocus,
}: {
  settings: PencilSettingsState;
  dims: DimReasons;
  onReturnFocus: () => void;
}) {
  return (
    <>
      <Group divider={false}>
        <TraceField
          param={SMOOTHING_PARAM}
          name="Pencil smoothing"
          value={settings.smoothing}
          onValue={(value) => setPencilSettings({ ...pencilSettings(), smoothing: value })}
          onEndDrag={() => undefined}
          onCreate={() => undefined}
          onReturnFocus={onReturnFocus}
        />
        <Tooltip side="bottom" content={STABILISER_TOOLTIP}>
          <div>
            <TraceField
              param={STABILISER_PARAM}
              name="Pencil stabiliser"
              value={settings.stabiliser}
              onValue={(value) => setPencilSettings({ ...pencilSettings(), stabiliser: value })}
              onEndDrag={() => undefined}
              onCreate={() => undefined}
              onReturnFocus={onReturnFocus}
            />
          </div>
        </Tooltip>
      </Group>
      <Group>
        <Dim reason={dims.simulate}>
          <ToggleButton icon={Gauge} look="bar"
            label="Simulate pressure"
            tooltip="Simulate pressure: a slower stroke draws wider, for a mouse or a pen without pressure"
            pressed={settings.simulate}
            onPressedChange={(on) => dims.simulate || setPencilSettings({ ...pencilSettings(), simulate: on })}
          />
        </Dim>
      </Group>
      <Group>
        <Dim reason={dims.min}>
          <TraceField
            param={MIN_PARAM}
            name="Minimum width"
            width={112}
            value={settings.min}
            onValue={(value) => dims.min || setPencilSettings(withMin(pencilSettings(), value))}
            onEndDrag={() => undefined}
            onCreate={() => undefined}
            onReturnFocus={onReturnFocus}
          />
        </Dim>
        <Dim reason={dims.curve}>
          <ToggleGroup
            label="Pressure curve"
            options={CURVES}
            value={settings.curve}
            onChange={(curve) => dims.curve || setPencilSettings({ ...pencilSettings(), curve })}
            itemWidth={52}
            itemHeight={28}
            bar
            tooltipSide="bottom"
            onReturnFocus={onReturnFocus}
          />
        </Dim>
      </Group>
      <Group>
        <Eraser aria-hidden size={16} className="mr-1 text-[var(--toolbar-icon)]" />
        <ToggleGroup
          label="Erase"
          options={ERASE_MODES}
          value={settings.eraseSegment ? "segment" : "object"}
          onChange={(mode) => setPencilSettings({ ...pencilSettings(), eraseSegment: mode === "segment" })}
          itemWidth={64}
          itemHeight={28}
          bar
          tooltipSide="bottom"
          onReturnFocus={onReturnFocus}
        />
      </Group>
    </>
  );
}
