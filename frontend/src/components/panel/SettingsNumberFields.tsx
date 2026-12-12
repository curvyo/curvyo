import { useId, useRef, useState } from "react";

import { ValueField } from "@/components/panel/ValueField";
import { HELP_SETTINGS_FIELD } from "@/lib/sliderNames";
import { CHIP_IS_MESSAGE, outcomeOf, typedNumber } from "@/lib/settingsFieldText";
import { wattsLine } from "@/lib/headWatts";
import { FIELDS } from "@/lib/operationSettingsRows";
import type { SettingsField } from "@/lib/operationSettingsView";
import { type SettingsTrack, laserTrack, trackBar, trackShown, trackStepped, trackText, trackValueAt, trackZero } from "@/lib/settingsTrack";

interface SettingsNumberFieldsProps {
  /** The numbers the fields show. */
  numbers: { powerPct: number | null; speedMmMin: number | null; passes: number | null };
  /** The machine's maximum feed, where the Speed bar ends. */
  maxSpeed: number;
  /** The accessible name of a field ("Power, percent"). */
  nameOf: (field: SettingsField) => string;
  /** The material's number beside a typed field ("Material 60"), `null` for none. */
  lineOf?: (field: SettingsField) => string | null;
  /** The description for assistive technology ("Material 60 %"). */
  descriptionOf?: (field: SettingsField) => string | null;
  /** Types a number; the chip text, empty when taken. */
  onCommit: (field: SettingsField, value: number) => string;
  onReturnFocus: () => void;
  /** A field beside Passes (the Interval of a hatch, `specs/0111` ux-notes 6.2). */
  beside?: React.ReactNode;
  /** The width of a half-width field: 118 px below the list, 112 px in the unfolded row
   * (`specs/0111` `ux-notes.md` 6.2, two fields and a gap in its 228 px column); Speed spans two. */
  fieldWidth?: number;
  /** The active head's watts: Power shows "16 W of 40 W" under it (`specs/qg91-machine-heads`
   * criterion 13); absent without head watts. */
  headW?: number;
}

/** One number of an operation's settings: the laser's Power, Speed and Passes and a family's
 * numbers (customer 2026-11-29, Frage 438 A). */
interface SettingsValueFieldProps {
  /** The visible label inside the field ("Power", "Rows"). */
  label: string;
  /** The accessible name ("Power, percent"). */
  name: string;
  /** The number the field shows, `null` for none. */
  value: number | null;
  track: SettingsTrack;
  unit: string;
  /** The unit spelled out for `aria-valuetext` ("percent"). */
  unitWords: string;
  width: number;
  /** The muted line under the field ("Material 60"), `null` for none. */
  line?: string | null;
  /** The id of a line that explains the field (`aria-describedby`). */
  describedBy?: string;
  /** A second read-only line under `line` that follows the shown value, a drag included (the
   * watts line, `specs/qg91-machine-heads` HU13); not a field and not a Tab stop, but part of the
   * field's description. */
  liveLine?: (shown: number | null) => string | null;
  /** Sends the field's text; the session's chip text, empty when taken. */
  onCommit: (text: string) => string;
  onReturnFocus: () => void;
}

/**
 * One settings number as the panel's Value field with its bar (Frage 438 A; `docs/design-system.md`
 * "Plain fields, not sliders"): a press or a drag moves the shown value and commits it once when
 * it ends, so a drag is one step; Escape drops it. Up and Down commit a step each (Shift: ten).
 * Typing sends the text, the session answers with its chip, a cleared entry keeps the number.
 */
export function SettingsValueField(props: SettingsValueFieldProps) {
  const { label, name, value, track, unit, unitWords, width, line, describedBy, liveLine, onCommit, onReturnFocus } = props;
  const [draft, setDraft] = useState<number | null>(null);
  const liveId = useId();
  const pressing = useRef(false);
  const draftRef = useRef<number | null>(null);
  const shown = draft ?? value;
  const text = shown === null ? "" : trackShown(track, shown);
  const zero = trackZero(track);
  const live = liveLine?.(shown) ?? null;
  const described = [describedBy, live === null ? undefined : liveId].filter(Boolean).join(" ") || undefined;
  const show = (next: number | null) => {
    draftRef.current = next;
    setDraft(next);
  };
  const commit = (next: number) => {
    if (next !== value) onCommit(trackText(track, next));
  };
  // The end of a press or a drag: the one commit of the gesture.
  const release = () => {
    const next = draftRef.current;
    pressing.current = false;
    show(null);
    if (next !== null) commit(next);
  };
  return (
    <div
      className="flex flex-col"
      style={{ width }}
      onPointerDownCapture={(event) => {
        if (event.button === 0) pressing.current = true;
      }}
    >
      <ValueField
        label={label}
        smallLabel
        name={name}
        text={text}
        // A signed track's bar runs from its zero mark to the value (`0161` 29.1, N60).
        bar={zero === null ? trackBar(track, shown) : Math.max(zero, trackBar(track, shown))}
        barFrom={zero === null ? 0 : Math.min(zero, trackBar(track, shown))}
        zero={zero}
        mixed={false}
        resettable={false}
        noResetSlot
        width={width}
        help={HELP_SETTINGS_FIELD}
        unit={unit}
        valueNow={shown ?? track.min}
        valueMin={track.min}
        valueMax={track.max}
        unitWords={unitWords}
        describedBy={described}
        defaultText=""
        messages={CHIP_IS_MESSAGE}
        onPreview={(p, grid) => {
          const next = trackValueAt(track, p, grid);
          // A press or a drag shows the value; Home and End are a step of their own.
          if (pressing.current) show(next);
          else commit(next);
        }}
        onSettle={release}
        onStep={(steps, grid) => {
          if (shown !== null) commit(trackStepped(track, shown, steps, grid));
        }}
        onReset={() => undefined}
        onSubmit={(typed) => (typed.trim() === "" ? "unchanged" : outcomeOf(onCommit(typed)))}
        onCancel={() => {
          pressing.current = false;
          show(null);
        }}
        onReturnFocus={() => {
          if (pressing.current) release();
          onReturnFocus();
        }}
      />
      {line ? <span className="h-4 text-[11px] leading-4 tabular-nums text-[var(--panel-muted-fg)]">{line}</span> : null}
      {live === null ? null : (
        <span id={liveId} className="h-4 text-[11px] leading-4 tabular-nums text-[var(--panel-muted-fg)]">
          {live}
        </span>
      )}
    </div>
  );
}

function valueOf(numbers: SettingsNumberFieldsProps["numbers"], field: SettingsField): number | null {
  return field === "power" ? numbers.powerPct : field === "speed" ? numbers.speedMmMin : numbers.passes;
}

/**
 * The Power, Speed and Passes fields of one set (`specs/0028` `ux-notes.md` 8.3; Frage 438 A):
 * Power and Passes in a row, Speed under them across both (its "mm/min" value needs the room),
 * the Interval beside nothing under it. A field with a material number beside it shows
 * "Material 60" under itself. A typed number goes to the session, which answers with the chip.
 */
export function SettingsNumberFields(props: SettingsNumberFieldsProps) {
  const { numbers, maxSpeed, nameOf, lineOf, descriptionOf, onCommit, onReturnFocus, beside, fieldWidth = 118, headW } = props;
  const cell = (field: SettingsField, width: number) => {
    const entry = FIELDS.find((candidate) => candidate.field === field);
    const description = descriptionOf?.(field) ?? null;
    return (
      <SettingsValueField
        key={field}
        label={entry?.label ?? field}
        name={description ? `${nameOf(field)}, ${description}` : nameOf(field)}
        value={valueOf(numbers, field)}
        track={laserTrack(field, maxSpeed)}
        unit={entry?.unit ?? ""}
        unitWords={entry?.unitWords ?? ""}
        width={width}
        line={lineOf?.(field) ?? null}
        liveLine={field === "power" && headW !== undefined ? (shown) => wattsLine(shown, headW) : undefined}
        onCommit={(text) => onCommit(field, typedNumber(text))}
        onReturnFocus={onReturnFocus}
      />
    );
  };
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-start gap-1">
        {cell("power", fieldWidth)}
        {cell("passes", fieldWidth)}
      </div>
      {cell("speed", fieldWidth * 2 + 4)}
      {beside ? <div className="flex flex-wrap gap-1">{beside}</div> : null}
    </div>
  );
}
