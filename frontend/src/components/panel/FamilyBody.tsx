import { useLayoutEffect, useRef } from "react";

import { PresetStrip } from "@/components/panel/PresetStrip";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { type ColourConverters, ThreadPick } from "@/components/panel/ThreadPick";
import { ToolPick } from "@/components/panel/ToolPick";
import type { FamilyBody, OperationRow } from "@/lib/operationsView";
import { familyTrack } from "@/lib/settingsTrack";

interface FamilyBodyProps {
  row: OperationRow;
  body: FamilyBody;
  /** Types `text` into the row's field `field`: the field message, empty when it took. */
  onEdit: (field: string, text: string) => string;
  onReturnToRow: () => void;
  /** The list's window item key of the row, for its measured height. */
  rowKey: string;
  /** Reports the body's height, as the laser body does, so the window item fits it. */
  onHeight: (key: string, height: number) => void;
  /** The thread pick's colour converters; absent (a render without the session), every colour reads as black. */
  hsv?: ColourConverters;
}

/** One number field of a family row: the laser's settings Value field (UX unify 8, customer
 * 2026-11-29, Frage 438 A). */
interface NumberField {
  key: string;
  label: string;
  /** The word inside the field, when the label is too long for its width. */
  prefix?: string;
  unit: string;
  /** The unit spelled out for `aria-valuetext`. */
  unitWords: string;
  width: 112 | 228;
}

const PRESSURE: NumberField = { key: "pressure", label: "Pressure", unit: "%", unitWords: "percent", width: 112 };
const PASSES: NumberField = { key: "passes", label: "Passes", unit: "×", unitWords: "passes", width: 112 };
const SPEED: NumberField = { key: "speed", label: "Speed", unit: "mm/s", unitWords: "millimetres per second", width: 228 };
const MM = "millimetres";

const EMBROIDERY: Record<string, NumberField[][]> = {
  running: [[{ key: "stitch_length_mm", label: "Stitch length", unit: "mm", unitWords: MM, width: 228 }]],
  tatami: [
    [
      { key: "angle_deg", label: "Angle", unit: "°", unitWords: "degrees", width: 112 },
      { key: "row_spacing_mm", label: "Row spacing", prefix: "Rows", unit: "mm", unitWords: MM, width: 112 },
    ],
    [{ key: "max_stitch_mm", label: "Max stitch", prefix: "Max", unit: "mm", unitWords: MM, width: 112 }],
  ],
  satin: [[{ key: "zigzag_spacing_mm", label: "Zigzag spacing", unit: "mm", unitWords: MM, width: 228 }]],
};

const PER_MIN = "millimetres per minute";
const DEPTH: NumberField = { key: "depth_mm", label: "Depth", unit: "mm", unitWords: MM, width: 112 };
const FEED: NumberField = { key: "feed_mm_min", label: "Feed", unit: "mm/min", unitWords: PER_MIN, width: 228 };
const PLUNGE: NumberField = { key: "plunge_mm_min", label: "Plunge", unit: "mm/min", unitWords: PER_MIN, width: 228 };

const ROW = "flex items-center gap-1";
const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";
const TEXT_BUTTON =
  "flex h-7 w-fit items-center rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)] px-2 text-xs text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9";

/** The converters before the session exists: every colour reads as black. */
const NO_COLOUR: ColourConverters = { hsvOf: () => [-1, 0, 0], rgbOf: () => 0 };

function text(value: unknown): string {
  return value === null || value === undefined ? "" : String(value);
}

function numberOf(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

/**
 * The unfolded body of a plotter, embroidery or CNC row (ADR 0098 decision 3, UX unify 6 and 8;
 * `0159` 7.2, `0160` 5.3, `0161` 6.3): the family's numbers in the laser's Value fields with their bars, its
 * choices as Choice strips, the thread as the colour pick of `0160` 5.3 and the CNC tool as the
 * pick of the page's tools (`0161` 6.3). Every commit is the family's own step; Reset to tool is
 * one step for both feeds.
 */
export function FamilyBodyView({ row, body, onEdit, onReturnToRow, rowKey, onHeight, hsv = NO_COLOUR }: FamilyBodyProps) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return undefined;
    const report = () => onHeight(rowKey, Math.ceil(element.getBoundingClientRect().height));
    report();
    const observer = new ResizeObserver(report);
    observer.observe(element);
    return () => observer.disconnect();
  }, [onHeight, rowKey]);
  // The session's message is the chip, as on a laser row.
  const commit = (f: NumberField) => (typed: string) => onEdit(f.key, typed);
  const field = (f: NumberField, values: Record<string, unknown>) => (
    <SettingsValueField
      key={f.key}
      label={f.prefix ?? f.label}
      name={`${f.label}, ${f.unit}`}
      value={numberOf(values[f.key])}
      track={familyTrack(f.key, values)}
      unit={f.unit}
      unitWords={f.unitWords}
      width={f.width}
      onCommit={commit(f)}
      onReturnFocus={onReturnToRow}
    />
  );
  const rows = (lines: NumberField[][], values: Record<string, unknown>) =>
    lines.map((line) => (
      <div key={line.map((f) => f.key).join("-")} className={ROW}>
        {line.map((f) => field(f, values))}
      </div>
    ));
  let content;
  if (body.family === "plotter") {
    // `0159` 7.2: Cut has Pressure and Passes in one row, then Speed; Draw Pressure and Speed.
    const lines = body.kind === "cut" ? [[PRESSURE, PASSES], [SPEED]] : [[PRESSURE], [SPEED]];
    content = rows(lines, body.fields);
  } else if (body.family === "embroidery") {
    const lines = EMBROIDERY[body.kind] ?? [];
    content = (
      <>
        <ThreadPick
          hex={text(body.fields.thread ?? row.thread)}
          colour={hsv}
          onCommit={(hex) => onEdit("thread", hex)}
          onReturnFocus={onReturnToRow}
        />
        {body.kind === "running" ? (
          <>
            {rows(lines, body.fields)}
            <PresetStrip
              label="Repeats"
              cells={["1", "3", "5"].map((n) => ({ id: n, label: `${n} ×`, tooltip: `${n} ×`, content: `${n} ×` }))}
              value={text(body.fields.repeats)}
              onPress={(id) => onEdit("repeats", id)}
              onReturnFocus={onReturnToRow}
              width="w-[228px]"
            />
          </>
        ) : (
          rows(lines, body.fields)
        )}
      </>
    );
  } else {
    const values = body.fields;
    const passes = Number(values.passes ?? 0);
    const typed = values.feedTyped === true || values.plungeTyped === true;
    content = (
      <>
        <ToolPick tools={body.tools} value={text(values.tool)} onPick={(id) => onEdit("tool", id)} onReturnFocus={onReturnToRow} />
        <PresetStrip
          label="Side"
          cells={[
            { id: "outside", label: "Outside", tooltip: "Outside", content: "Outside" },
            { id: "inside", label: "Inside", tooltip: "Inside", content: "Inside" },
          ]}
          value={text(values.side)}
          onPress={(id) => onEdit("side", id)}
          onReturnFocus={onReturnToRow}
          width="w-[228px]"
        />
        <div className={ROW}>
          {field(DEPTH, values)}
          {passes > 0 ? <span className={`${MUTED} pl-1`}>{passes === 1 ? "1 pass" : `${passes} passes`}</span> : null}
        </div>
        <PresetStrip
          label="Direction"
          cells={[
            { id: "conventional", label: "Conventional", tooltip: "Conventional", content: "Conventional" },
            { id: "climb", label: "Climb", tooltip: "Climb", content: "Climb" },
          ]}
          value={text(values.direction)}
          onPress={(id) => onEdit("direction", id)}
          onReturnFocus={onReturnToRow}
          width="w-[228px]"
        />
        {field(FEED, values)}
        {values.feedTyped === true ? <p className={MUTED}>Tool {text(values.toolFeed)}</p> : null}
        {field(PLUNGE, values)}
        {values.plungeTyped === true ? <p className={MUTED}>Tool {text(values.toolPlunge)}</p> : null}
        {typed ? (
          <button
            type="button"
            className={TEXT_BUTTON}
            onClick={() => onEdit("reset_to_tool", "")}
          >
            Reset to tool
          </button>
        ) : null}
      </>
    );
  }
  return (
    <div ref={box} className="flex flex-col gap-2 py-2">
      {content}
    </div>
  );
}
