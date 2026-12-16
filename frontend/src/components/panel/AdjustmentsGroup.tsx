import { Pencil } from "lucide-react";
import { Fragment, useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { AdjustGlyph } from "@/components/panel/AdjustGlyphs";
import { AdjustmentsHeader, HEADER_BUTTON } from "@/components/panel/AdjustmentsHeader";
import { AdjustStrength } from "@/components/panel/AdjustStrength";
import { AdjustStepRow, DerivedRow, type StepActions } from "@/components/panel/AdjustStepRow";
import { BackgroundToggle } from "@/components/panel/BackgroundToggle";
import { DitherModeStrip } from "@/components/panel/DitherStrip";
import { PictureDitherFields } from "@/components/panel/PictureDitherFields";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { Tooltip } from "@/components/ui/tooltip";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import type { AdjustmentsApi } from "@/hooks/useAdjustments";
import { useStepDrag } from "@/hooks/useStepDrag";
import {
  bandBreak,
  insertedAt,
  kindsOf,
  openAfterInsert,
  openAfterMove,
  openAfterRemove,
  typedField,
} from "@/lib/adjustText";
import type { AddButton, AdjustmentsView, PresetKey, StepRow } from "@/lib/adjustmentsView";
import { Button } from "@/components/ui/button";
import { OverrideRow } from "@/components/panel/CloneBlock";
import { ADJUSTMENTS_SEGMENTS } from "@/lib/cloneText";
import { AlertLine } from "@/components/ui/notice";
import { autoOpen, changedMarker, foldedRows, isExpert, setAdvancedOpen, useAdvancedOpen } from "@/lib/advancedFold";

const RULE = { background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" };

/** The strip's fixed rows (`specs/cb8k` `ux-notes.md` §2): Laser (auto), Photo, Graphics /
 * Black and white, Line art, Expert / Dot raster, Newspaper (the last row only while open). */
const PRESET_BREAK = ["graphics", "expert"];

function Hairline() {
  return <div aria-hidden className="my-1 h-px" style={RULE} />;
}

/** The add toolbar (`ux-notes.md` §3.5): step glyph buttons, one Tab stop, arrows move, Enter or
 * Space presses. Rows with no button are not drawn. */
function AddToolbar({ rows, onAdd }: { rows: AddButton[][]; onAdd: (kind: AddButton["kind"]) => void }) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const [stop, setStop] = useState(0);
  const flat = rows.flat();
  if (flat.length === 0) return null;
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const next = Math.min(flat.length - 1, Math.max(0, stop + step));
    setStop(next);
    refs.current[next]?.focus();
  };
  const starts = rows.map((_, r) => rows.slice(0, r).reduce((n, row) => n + row.length, 0));
  return (
    <div role="toolbar" aria-label="Add adjustment" className="flex flex-col gap-1" onKeyDown={onKeyDown}>
      {rows.map((row, r) => (
        <div key={r} className="flex gap-1">
          {row.map((button, b) => {
            const index = starts[r] + b;
            return (
              <Tooltip key={button.kind} side="top" content={button.name}>
                <button
                  ref={(node) => {
                    refs.current[index] = node;
                  }}
                  type="button"
                  aria-label={button.name}
                  tabIndex={index === stop ? 0 : -1}
                  onFocus={() => setStop(index)}
                  onClick={() => onAdd(button.kind)}
                  className={HEADER_BUTTON}
                >
                  <AdjustGlyph kind={button.kind} />
                </button>
              </Tooltip>
            );
          })}
        </div>
      ))}
    </div>
  );
}

/** The step list with its bands, drag and arrows (`ux-notes.md` §3.6, §3.7). */
function StepList({
  rows,
  adjust,
  open,
  setOpen,
  label = "Adjustment steps",
}: {
  rows: StepRow[];
  adjust: AdjustmentsApi;
  open: ReadonlySet<number>;
  setOpen: (next: Set<number>) => void;
  /** "Steps in progress" for the busy rows of the folded block (`specs/cb8k` criterion 46). */
  label?: string;
}) {
  const list = useRef<HTMLUListElement>(null);
  const arm = useDeleteArm();
  const [stop, setStop] = useState(0);
  // The row a keyboard move went to: its name takes the focus again once the list is drawn.
  const moved = useRef<number | null>(null);
  useEffect(() => {
    const at = moved.current;
    if (at === null) return;
    moved.current = null;
    setStop(at);
    list.current?.querySelector<HTMLElement>(`[data-adjust-row="${at}"] [data-adjust-name]`)?.focus();
  }, [rows]);
  const moveTo = (from: number, to: number) => {
    // One drag is one step "Edit adjustments" (criterion 2).
    if (adjust.moveTo(from, to)) setOpen(openAfterMove(open, from, to));
  };
  const { drag, start } = useStepDrag(rows, list, moveTo);
  const actions: StepActions = {
    fold: (index) => {
      const next = new Set(open);
      if (!next.delete(index)) next.add(index);
      setOpen(next);
    },
    setEnabled: (index, on) => void adjust.setEnabled(index, on),
    trash: (row) => {
      const index = row.index as number;
      arm.press(`adj:${index}`, `Press again to remove ${row.name}`, () => {
        if (adjust.remove(index)) setOpen(openAfterRemove(open, index));
        return `${row.name} removed`;
      });
    },
    move: (index, up) => {
      const to = index + (up ? -1 : 1);
      if (!adjust.move(index, up)) return;
      setOpen(openAfterMove(open, index, to));
      if (list.current?.querySelector(`[data-adjust-row="${index}"]`)?.contains(document.activeElement)) moved.current = to;
    },
    editField: (index, field, text) => adjust.editField(index, field.key, typedField(text)),
    stretch: (index) => void adjust.stretch(index),
    dragStart: (index, event) => start(index, event),
    curve: (index) => ({
      add: (input, output) => adjust.addCurvePoint(index, input, output),
      move: (point, input, output) => void adjust.moveCurvePoint(index, point, input, output),
      remove: (point) => void adjust.removeCurvePoint(index, point),
    }),
    straighten: (index) => void adjust.straightenCurve(index),
    channelPreset: (index, preset) => void adjust.setChannelPreset(index, preset),
    openCrop: (index) => void adjust.openCrop(index),
    cropBarRow: adjust.view?.cropBarRow ?? null,
    ai: adjust.ai,
  };
  const onKeyDown = (event: KeyboardEvent<HTMLUListElement>) => {
    if (!(event.target as HTMLElement).hasAttribute("data-adjust-name") || event.altKey) return;
    const names = [...(list.current?.querySelectorAll<HTMLElement>("[data-adjust-name]") ?? [])];
    const at = names.indexOf(event.target as HTMLElement);
    const next =
      event.key === "ArrowDown" ? at + 1 : event.key === "ArrowUp" ? at - 1 : event.key === "Home" ? 0 : event.key === "End" ? names.length - 1 : null;
    if (next === null || next < 0 || next >= names.length) return;
    event.preventDefault();
    setStop(next);
    names[next].focus();
  };
  return (
    <>
      <ul
        ref={list}
        role="list"
        aria-label={label}
        className="flex flex-col gap-1"
        style={drag && drag.slot === null ? { cursor: "not-allowed" } : undefined}
        onKeyDown={onKeyDown}
      >
        {rows.map((row, i) => (
          // Keyed by position: a move changes the rows' contents, not their elements, and the focus
          // follows the moved row (`moved` above).
          <Fragment key={i}>
            {bandBreak(rows, i) ? <li aria-hidden role="presentation" className="my-1 h-px" style={RULE} /> : null}
            <AdjustStepRow
              row={row}
              position={i}
              total={rows.length}
              unfolded={open.has(i)}
              armed={arm.armed === `adj:${i}`}
              dragSource={drag?.from === i && drag.slot !== null}
              insertion={drag && drag.slot === i ? "top" : drag && drag.slot === rows.length && i === rows.length - 1 ? "bottom" : null}
              tabStop={i === Math.min(stop, rows.length - 1)}
              onFocusRow={() => setStop(i)}
              actions={actions}
            />
          </Fragment>
        ))}
      </ul>
      {drag ? (
        <div
          aria-hidden
          className="pointer-events-none fixed z-50 rounded-[8px] bg-[var(--toolbar-bg)] px-2 py-1 text-sm text-[var(--toolbar-icon)] opacity-70"
          style={{ left: drag.x + 8, top: drag.y + 8 }}
        >
          {drag.name}
        </div>
      ) : null}
      <p role="status" className="sr-only">
        {arm.status}
      </p>
    </>
  );
}

interface GroupProps {
  adjust: AdjustmentsApi;
  view: AdjustmentsView;
  /** The picture's name: the group is "Adjustments of <name>" (`specs/cb8k` criterion 33). */
  name: string;
  onToggleBeforeAfter: () => void;
  onReturnFocus: () => void;
  /** Escape anywhere in the block outside a field, a consent or an armed trash: the focus goes
   * to the picture row (`specs/cb8k` criterion 38). */
  onEscape: () => void;
}

/**
 * The Adjustments group of the open picture row of an Image operation (`specs/cb8k` slice 4;
 * `specs/0135-image-optimisation` `ux-notes.md` §3): header, a clone's override row, the Preset strip in two fixed rows, the picture's Dither
 * strip in three (§3.10), Strength, the dither mode's fields, the derived
 * rows with Make editable while a preset runs, the add toolbar and the manual step list. The
 * session decides everything; the group shows its view and sends presses back.
 */
export function AdjustmentsGroup({ adjust, view, name, onToggleBeforeAfter, onReturnFocus, onEscape }: GroupProps) {
  const headingId = useId();
  const topId = useId();
  const bottomId = useId();
  const [open, setOpen] = useState<ReadonlySet<number>>(() => new Set());
  const [foldedOpen, setFoldedOpen] = useState<ReadonlySet<number>>(() => new Set());
  // The Advanced fold (`specs/cb8k` criteria 41 to 47): the app-session state, or open by itself
  // for an Expert picture (on mount and when it becomes Expert from outside the strip).
  const session = useAdvancedOpen();
  const expert = isExpert(view);
  const [auto, setAuto] = useState(() => autoOpen(null, expert, false, false));
  const wasExpert = useRef(expert);
  const stripPick = useRef(false);
  useEffect(() => {
    setAuto((current) => autoOpen(wasExpert.current, expert, current, stripPick.current));
    wasExpert.current = expert;
    stripPick.current = false;
  }, [expert]);
  const advanced = session || auto;
  const toggleAdvanced = () => {
    // Only a press writes the session state; it wins over the auto-open until the next mount.
    setAuto(false);
    setAdvancedOpen(!advanced);
  };
  // A busy row keeps its place in the folded view while it holds the focus (criterion 46).
  const [focusedRow, setFocusedRow] = useState<number | null>(null);
  const busy = advanced ? [] : foldedRows(view, focusedRow);
  const group = useRef<HTMLDivElement>(null);
  const focusFirst = useRef(false);
  const added = useRef<string[] | null>(null);
  const kinds = useRef<string[]>([]);
  useEffect(() => {
    kinds.current = kindsOf(view.steps);
  });
  // After Make editable the focus goes to the first manual row; after an add the new row is
  // unfolded and its first field takes the focus (`ux-notes.md` §3.4, §3.5), once it is drawn.
  useEffect(() => {
    if (focusFirst.current && view.steps.length > 0) {
      focusFirst.current = false;
      group.current?.querySelector<HTMLElement>("[data-adjust-name]")?.focus();
    }
    const before = added.current;
    if (before === null) return;
    added.current = null;
    const at = insertedAt(before, kindsOf(view.steps));
    if (at === null) return;
    setOpen((now) => openAfterInsert(now, at));
    window.requestAnimationFrame(() => {
      group.current?.querySelector<HTMLElement>(`[data-adjust-row="${at}"] [role="spinbutton"]`)?.focus();
    });
  }, [view.steps]);

  const addRows = [view.addTone, view.addGeometry].filter((row) => row.length > 0);
  const add = (kind: AddButton["kind"]) => {
    const before = kinds.current;
    // The session inserts at the pipeline place: the new row is where the kinds first differ.
    if (adjust.addStep(kind)) added.current = before;
  };

  return (
    <div
      ref={group}
      role="group"
      aria-labelledby={headingId}
      data-adjustments=""
      className="flex min-w-0 flex-col gap-0.5"
      onKeyDown={(event) => {
        // Innermost first: a field reverts, a consent cancels and a trash disarms on their own
        // and stop the key; anything else hands the focus to the picture row.
        if (event.key !== "Escape" || event.defaultPrevented || event.target instanceof HTMLInputElement) return;
        event.preventDefault();
        event.stopPropagation();
        onEscape();
      }}
    >
      <span id={headingId} className="sr-only">
        {`Adjustments of ${name}`}
      </span>
      <AdjustmentsHeader
        view={view}
        adjust={adjust}
        onToggleBeforeAfter={onToggleBeforeAfter}
        advanced={advanced}
        controls={`${topId} ${bottomId}`}
        changed={changedMarker(view, advanced)}
        onToggleAdvanced={toggleAdvanced}
      />
      {view.cloneRow ? (
        <OverrideRow
          label="Adjustments"
          // The header names the block: no second "Adjustments" above the switch (customer
          // review of slice 6).
          hideLabel
          segments={ADJUSTMENTS_SEGMENTS}
          state={view.cloneRow}
          // Original's is Follow original; Own copies the original's adjustments whole.
          onSet={(own) => void (own ? adjust.ownAdjustments() : adjust.followOriginal())}
          onReturnFocus={onReturnFocus}
          onPressedAt={() => undefined}
        />
      ) : null}
      {view.memoryLine ? (
        <AlertLine>
          {view.memoryLine}
        </AlertLine>
      ) : null}
      {advanced ? (
        <div id={topId} data-advanced-top="" className="flex min-w-0 flex-col gap-0.5">
          <PresetStrip
            label="Preset"
            width="w-full"
            tooltipSide="top"
            fixedRows={{ breakAfter: PRESET_BREAK }}
            cells={view.presets.map((preset) => ({
              id: preset.key,
              content: preset.cell,
              label: preset.name,
              tooltip: preset.tooltip,
              openGroup: preset.openGroup,
            }))}
            value={view.presets.find((preset) => preset.pressed)?.key ?? null}
            onPress={(key) => {
              // A pick of Expert inside the strip keeps Advanced as it is (criterion 45).
              stripPick.current = true;
              adjust.pickPreset(key as PresetKey);
            }}
            // The focus stays on the strip: the arrows keep working.
            onReturnFocus={() => undefined}
          />
          {/* The picture's Dither strip under the Preset strip, no label (P28); its mode's fields
              after Strength, so a preset pick moves nothing above. */}
          <div className="mt-0.5">
            <DitherModeStrip dither={view.dither} onPress={(mode) => void adjust.setDither(mode)} />
          </div>
        </div>
      ) : null}
      {view.strength ? (
        <AdjustStrength
          value={view.strength.value}
          onHold={adjust.holdStrength}
          onCancel={adjust.cancelStrength}
          onSet={adjust.setStrength}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
      {view.background !== null ? <BackgroundToggle view={view.background} steps={adjust.ai} /> : null}
      {advanced ? (
        <div id={bottomId} data-advanced-bottom="" className="flex min-w-0 flex-col gap-0.5">
          <PictureDitherFields dither={view.dither} onEdit={adjust.editDitherField} onReturnFocus={onReturnFocus} />
          {view.derived ? (
            <>
              <Hairline />
              <p className="h-4 text-xs text-[var(--panel-muted-fg)]">{view.derived.line}</p>
              <ul role="list" aria-label="Steps from preset" className="flex flex-col gap-0.5">
                {view.derived.rows.map((row, i) => (
                  <DerivedRow key={`${i}:${row.kind}`} row={row} />
                ))}
              </ul>
              <Button icon={Pencil} className="w-full"
                onClick={() => {
                  if (adjust.makeEditable()) focusFirst.current = true;
                }}
              >
                Make editable
              </Button>
            </>
          ) : null}
          {/* No lone hairline: it parts the add toolbar or the steps from what is above. */}
          {addRows.length > 0 || view.steps.length > 0 ? <Hairline /> : null}
          {addRows.length > 0 ? <AddToolbar rows={addRows} onAdd={add} /> : null}
          {view.steps.length > 0 ? <StepList rows={view.steps} adjust={adjust} open={open} setOpen={setOpen} /> : null}
        </div>
      ) : null}
      {busy.length > 0 ? (
        <div
          data-busy-rows=""
          className="flex min-w-0 flex-col"
          onFocus={(event) => {
            // The row's stack index.
            const at = (event.target as HTMLElement).closest("[data-adjust-row]")?.getAttribute("data-adjust-row");
            setFocusedRow(at === undefined || at === null ? null : Number(at));
          }}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setFocusedRow(null);
          }}
        >
          <Hairline />
          <StepList rows={busy} adjust={adjust} open={foldedOpen} setOpen={setFoldedOpen} label="Steps in progress" />
        </div>
      ) : null}
    </div>
  );
}
