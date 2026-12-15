import { ChevronDown, ChevronUp, Crop, MoveHorizontal, Power, PowerOff, Trash2, TriangleAlert } from "lucide-react";
import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import { useState } from "react";
import type { KeyboardEvent, PointerEvent, ReactNode } from "react";

import { AdjustGlyph } from "@/components/panel/AdjustGlyphs";
import { AiStepBody } from "@/components/panel/AiStepBody";
import { type CurveActions, CurvesGraph } from "@/components/panel/CurvesGraph";
import { EntryField } from "@/components/panel/EntryField";
import { fieldLabelWidth } from "@/lib/fieldLabelWidth";
import { LevelsGraph } from "@/components/panel/LevelsGraph";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE } from "@/hooks/useDeleteArm";
import { fieldStep, fieldText, typedField } from "@/lib/adjustText";
import type { AiSteps } from "@/lib/aiSteps";
import type { StepField, StepRow } from "@/lib/adjustmentsView";

const CONTROL =
  "flex h-6 w-6 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

/** What a manual row asks of the list: the session calls and the row's own states. */
export interface StepActions {
  fold: (index: number) => void;
  setEnabled: (index: number, on: boolean) => void;
  /** A press on the trash: arms it, or removes the row when armed. */
  trash: (row: StepRow) => void;
  move: (index: number, up: boolean) => void;
  editField: (index: number, field: StepField, text: string) => string;
  /** The Stretch button of a Levels row. */
  stretch: (index: number) => void;
  /** A pointer press on the glyph or name starts a reorder drag. */
  dragStart: (index: number, event: PointerEvent<HTMLElement>) => void;
  /** The Curves graph's point edits of row `index`. */
  curve: (index: number) => CurveActions;
  /** The Straight curve button of row `index`. */
  straighten: (index: number) => void;
  /** Channel preset cell `preset` of Channel mix row `index`. */
  channelPreset: (index: number, preset: number) => void;
  /** Crop on the canvas of Crop row `index`. */
  openCrop: (index: number) => void;
  /** The Crop row the Crop bar edits, or `null`. */
  cropBarRow: number | null;
  /** The AI steps' Run, download and stored-result commands (slice 3). */
  ai: AiSteps | null;
}

interface RowProps {
  row: StepRow;
  position: number;
  total: number;
  unfolded: boolean;
  armed: boolean;
  dragSource: boolean;
  insertion: "top" | "bottom" | null;
  /** The roving Tab stop of the list. */
  tabStop: boolean;
  onFocusRow: () => void;
  actions: StepActions;
}

/** Remove background's fields (UI review 2026-11-23): "Edge softness 20 %" needs 136 px, so
 * Threshold (120, "100 %") wraps to its own row of the 228 px body column. */
const MASK_FIELD_WIDTHS: Record<string, number> = { softness_pct: 136, threshold_pct: 120 };

/** Laser grey's fields (`specs/cb8k-image-sharpen` `ux-notes.md` §1): Radius 112, Colour contrast
 * about 148 px on its own row, widened so "100 %" never touches the measured label. */
function laserGreyWidth(key: string): number | undefined {
  if (key !== "contrast_pct") return undefined;
  return Math.max(148, Math.ceil(6 + fieldLabelWidth("Colour contrast") + 8 + fieldLabelWidth("100 %") + 8));
}

/** The width of `field` in a row of `kind`; `undefined` is the 112 px default. */
function fieldWidth(kind: string, key: string): number | undefined {
  if (kind === "remove_background") return MASK_FIELD_WIDTHS[key];
  if (kind === "laser_grey") return laserGreyWidth(key);
  return undefined;
}

function FieldView({
  row,
  field,
  actions,
  width = 112,
}: {
  row: StepRow;
  field: StepField;
  actions: StepActions;
  width?: number;
}) {
  const index = row.index as number;
  return (
    <div data-adjust-field={field.key}>
      <EntryField
        label={`${row.name} ${field.label}${field.unit === "" ? "" : `, ${field.unit}`}`}
        prefix={field.label}
        shown={fieldText(field.value, field.decimals)}
        mixed={false}
        suffix={field.unit === "" ? undefined : field.unit}
        width={width}
        gutter={field.unit === "" ? 8 : undefined}
        commitOnBlur
        inputMode="decimal"
        messages={{ range: field.range }}
        stepText={fieldStep(field.decimals)}
        onSubmit={(text) => {
          const typed = typedField(text);
          if (!Number.isFinite(typed)) return "invalid:range";
          if (Number(typed.toFixed(field.decimals)) === Number(field.value.toFixed(field.decimals))) return "unchanged";
          return actions.editField(index, field, text) === "" ? "committed" : "invalid:range";
        }}
        onReturnFocus={() => undefined}
      />
    </div>
  );
}

/** A key on the name button: Enter or Space folds, Delete arms or removes, Alt+Up and Alt+Down
 * move inside the band, Right goes to the row's power toggle (Space there); the plain Up and Down
 * are the list's. The row's other buttons are no Tab stops (`ux-notes.md` §13). */
function onNameKey(event: KeyboardEvent, row: StepRow, armed: boolean, actions: StepActions) {
  const index = row.index as number;
  if (!event.altKey && event.key === "ArrowRight") {
    const power = (event.currentTarget as HTMLElement).closest("li")?.querySelector<HTMLElement>("[data-adjust-power]");
    if (power) {
      event.preventDefault();
      power.focus();
    }
  } else if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
    event.preventDefault();
    if (event.key === "ArrowUp" ? row.up : row.down) actions.move(index, event.key === "ArrowUp");
  } else if (event.key === "Delete" || (armed && event.key === "Enter")) {
    event.preventDefault();
    actions.trash(row);
  }
}

/** One manual step row (`ux-notes.md` §3.6): glyph, name (a button that folds), power, armed trash,
 * a gap, the arrows; line 2 the numbers, or the fields when unfolded. An unknown step has its
 * trash only. */
export function AdjustStepRow(props: RowProps) {
  const { row, armed, actions } = props;
  const index = row.index as number;
  const muted = !row.enabled || row.presetInUse;
  const key = `adj:${index}`;
  return (
    <li
      data-adjust-row={index}
      data-adjust-kind={row.kind}
      aria-posinset={props.position + 1}
      aria-setsize={props.total}
      {...{ [ARM_ZONE]: key }}
      className={`relative flex flex-col rounded-[5px] px-1 ${props.dragSource ? "bg-[color-mix(in_srgb,var(--toolbar-icon)_8%,transparent)]" : ""}`}
    >
      {props.insertion ? (
        <div
          aria-hidden
          data-insertion={props.insertion}
          className="pointer-events-none absolute left-0 right-0 h-[2px] bg-[var(--editor-accent)]"
          style={props.insertion === "top" ? { top: 0 } : { bottom: 0 }}
        />
      ) : null}
      <div className={`flex flex-col rounded-[5px] ${armed ? "bg-[var(--destructive-soft)]" : ""}`}>
        <div
          className="flex h-[26px] shrink-0 items-center gap-1"
          onPointerDown={(event) => {
            if (!row.unknown && (event.target as HTMLElement).closest("button:not([data-adjust-name]), input") === null) {
              actions.dragStart(index, event);
            }
          }}
        >
          <span className="flex h-4 w-4 shrink-0 items-center justify-center text-[var(--toolbar-icon)]">
            <AdjustGlyph kind={row.kind} />
          </span>
          <Tooltip side="left" content={row.name}>
            <button
              type="button"
              data-adjust-name=""
              tabIndex={props.tabStop ? 0 : -1}
              aria-expanded={row.unknown ? undefined : props.unfolded}
              aria-label={row.accessibleName}
              onFocus={props.onFocusRow}
              onClick={() => !row.unknown && actions.fold(index)}
              onKeyDown={(event) => onNameKey(event, row, armed, actions)}
              className={`min-w-0 flex-1 truncate rounded-[5px] text-left text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] ${muted ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
            >
              {row.name}
            </button>
          </Tooltip>
          {row.unknown ? null : (
            <Tooltip side="left" content={`Use ${row.name}`}>
              <button
                type="button"
                data-adjust-power=""
                tabIndex={-1}
                onKeyDown={(event) => {
                  if (event.key !== "ArrowLeft") return;
                  event.preventDefault();
                  (event.currentTarget.closest("li")?.querySelector("[data-adjust-name]") as HTMLElement | null)?.focus();
                }}
                aria-pressed={row.enabled}
                aria-label={`Use ${row.name}`}
                onClick={() => actions.setEnabled(index, !row.enabled)}
                className={CONTROL}
              >
                {row.enabled ? <Power {...GLYPH} aria-hidden /> : <PowerOff {...GLYPH} aria-hidden />}
              </button>
            </Tooltip>
          )}
          <Tooltip side="left" content={armed ? "Press again to remove" : "Remove"}>
            <button
              type="button"
              {...{ [ARM_TRASH]: key }}
              tabIndex={-1}
              aria-label={armed ? `Press again to remove ${row.name}` : `Remove ${row.name}`}
              onClick={() => actions.trash(row)}
              className={
                armed
                  ? "flex h-[22px] w-[22px] shrink-0 items-center justify-center rounded-[5px] bg-[var(--destructive)] text-white"
                  : CONTROL
              }
            >
              <Trash2 {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
          {row.unknown ? null : (
            <>
              <span className="w-1 shrink-0" />
              {row.up ? (
                <Tooltip side="left" content="Move up">
                  <button type="button" tabIndex={-1} aria-label={`Move ${row.name} up`} onClick={() => actions.move(index, true)} className={CONTROL}>
                    <ChevronUp {...GLYPH} aria-hidden />
                  </button>
                </Tooltip>
              ) : (
                <span className="h-6 w-6 shrink-0" aria-hidden />
              )}
              {row.down ? (
                <Tooltip side="left" content="Move down">
                  <button type="button" tabIndex={-1} aria-label={`Move ${row.name} down`} onClick={() => actions.move(index, false)} className={CONTROL}>
                    <ChevronDown {...GLYPH} aria-hidden />
                  </button>
                </Tooltip>
              ) : (
                <span className="h-6 w-6 shrink-0" aria-hidden />
              )}
            </>
          )}
        </div>
        {props.unfolded && !row.unknown ? null : (
          <p title={row.line} className="h-4 truncate pl-5 text-[11px] leading-4 tabular-nums text-[var(--panel-muted-fg)]">
            {/* An out-of-date stored result: the 12 px warn triangle before "Out of date · " (§8). */}
            {row.line.startsWith("Out of date") ? (
              <TriangleAlert {...SMALL_GLYPH} aria-hidden className="mr-1 inline-block align-[-2px] text-[var(--toolbar-icon)]" />
            ) : null}
            {row.line}
          </p>
        )}
      </div>
      {props.unfolded && !row.unknown ? (
        <div data-adjust-body="" className="ml-5 mt-0.5 mb-2 flex w-[228px] flex-wrap gap-1">
          {row.kind === "levels" ? (
            <LevelsGraph
              row={row}
              onSet={(key, value) => {
                const field = row.fields.find((f) => f.key === key);
                if (field) actions.editField(index, field, String(value));
              }}
            />
          ) : null}
          {row.body?.kind === "curve" ? (
            <CurvesBody row={row} points={row.body.points} actions={actions} />
          ) : (
            <>
              {row.body?.kind === "channel_mix" ? (
                <PresetStrip
                  label="Channel preset"
                  width="w-full"
                  tooltipSide="top"
                  cells={row.body.presets.map((preset, i) => ({
                    id: String(i),
                    content: preset.cell,
                    label: preset.name,
                    tooltip: preset.cell === preset.name ? "" : preset.name,
                  }))}
                  value={(() => {
                    const at = row.body.presets.findIndex((preset) => preset.pressed);
                    return at < 0 ? null : String(at);
                  })()}
                  onPress={(id) => actions.channelPreset(index, Number(id))}
                  onReturnFocus={() => undefined}
                />
              ) : null}
              {row.kind === "upscale" ? (
                <PresetStrip
                  label="Factor"
                  width="w-[120px]"
                  tooltipSide="top"
                  cells={["2", "4"].map((f) => ({ id: f, content: `${f}\u00d7`, label: `${f}\u00d7`, tooltip: "" }))}
                  value={String(row.fields.find((f) => f.key === "factor")?.value ?? 2)}
                  onPress={(id) => {
                    const field = row.fields.find((f) => f.key === "factor");
                    if (field) actions.editField(index, field, id);
                  }}
                  onReturnFocus={() => undefined}
                />
              ) : (
                row.fields.map((field) => (
                  <FieldView key={field.key} row={row} field={field} actions={actions} width={fieldWidth(row.kind, field.key)} />
                ))
              )}
              {row.kind === "crop" ? (
                <Tooltip side="top" content="Crop on the canvas">
                  <button
                    type="button"
                    aria-label="Crop on the canvas"
                    aria-pressed={actions.cropBarRow === index}
                    onClick={() => actions.openCrop(index)}
                    className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)]"
                  >
                    <Crop {...GLYPH} aria-hidden />
                  </button>
                </Tooltip>
              ) : null}
              {row.body?.kind === "resize" ? (
                <>
                  <div
                    data-adjust-derived="height_px"
                    className="flex h-7 w-[112px] items-center justify-between rounded-[5px] border border-[var(--field-border)] px-2 text-sm tabular-nums text-[var(--field-derived-fg)]"
                  >
                    <span>Height</span>
                    <span>{row.body.heightPx} px</span>
                  </div>
                  <p className="h-4 w-full text-xs text-[var(--panel-muted-fg)]">{row.body.line}</p>
                </>
              ) : null}
              {row.body?.kind === "ai" ? <AiStepBody index={index} body={row.body} steps={actions.ai} /> : null}
            </>
          )}
          {row.kind === "levels" ? (
            <Tooltip side="top" content="Stretch to the picture's range">
              <button
                type="button"
                aria-label="Stretch"
                onClick={() => actions.stretch(row.index as number)}
                className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              >
                <MoveHorizontal {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          ) : null}
        </div>
      ) : null}
    </li>
  );
}

/** The body of a Curves row (`ux-notes.md` §3.8): the graph, beside it In and Out of the picked
 * point, "Point 2 of 4" and the Straight curve button. */
function CurvesBody({ row, points, actions }: { row: StepRow; points: [number, number][]; actions: StepActions }) {
  const index = row.index as number;
  const [picked, setPicked] = useState(0);
  const point = Math.min(picked, points.length - 1);
  const fields = row.fields.filter((f) => f.key === `in_${point}` || f.key === `out_${point}`);
  return (
    <div className="flex w-full gap-1">
      <CurvesGraph name={row.name} points={points} picked={point} onPick={setPicked} actions={actions.curve(index)} />
      <div className="flex w-[104px] flex-col gap-1">
        {fields.map((field) => (
          <FieldViewNarrow key={field.key} row={row} field={field} actions={actions} />
        ))}
        <div className="flex h-7 items-center justify-between">
          <p className="text-xs text-[var(--panel-muted-fg)]">
            Point {point + 1} of {points.length}
          </p>
          <Tooltip side="top" content="Straight curve">
            <button
              type="button"
              aria-label="Straight curve"
              onClick={() => actions.straighten(index)}
              className="flex h-7 w-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
            >
              {/* Draft 02's glyph: a square with its diagonal, unlike the Curves step glyph. */}
              <svg aria-hidden width={16} height={16} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round">
                <rect width={18} height={18} x={3} y={3} rx={2} />
                <path d="M7 17 17 7" />
              </svg>
            </button>
          </Tooltip>
        </div>
      </div>
    </div>
  );
}

/** [`FieldView`] at the 104 px of the Curves body. */
function FieldViewNarrow({ row, field, actions }: { row: StepRow; field: StepField; actions: StepActions }) {
  return <FieldView row={row} field={field} actions={actions} width={104} />;
}

/** One read-only row of the derived block (`ux-notes.md` §3.4): glyph, name, the resolved numbers. */
export function DerivedRow({ row }: { row: StepRow }): ReactNode {
  return (
    <li data-derived-row={row.kind} className="flex flex-col px-1" aria-label={row.accessibleName}>
      <div className="flex h-[26px] items-center gap-1 text-sm text-[var(--toolbar-icon)]">
        <span className="flex h-4 w-4 shrink-0 items-center justify-center">
          <AdjustGlyph kind={row.kind} />
        </span>
        <span className="min-w-0 flex-1 truncate">{row.name}</span>
      </div>
      <p title={row.line} className="h-4 truncate pl-5 text-[11px] leading-4 tabular-nums text-[var(--panel-muted-fg)]">
        {row.line}
      </p>
    </li>
  );
}
