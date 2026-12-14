// The rows of the Settings tab (`specs/3q0n-machine-setup-and-jog` UX notes 1.3, 1.6, 1.7, 1.8):
// name, `$n`, the value control of its kind, and the revert press of a changed row.
import { Undo2 } from "lucide-react";
import { useState } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { GLYPH, SEGMENT_ITEM, SEGMENT_STRIP, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import {
  AXIS_LETTERS,
  type SettingRow,
  changedText,
  fieldText,
  groupedValue,
  plainText,
  switchWord,
} from "@/lib/machineSettingsView";

/** The commands a row sends to the session; each returns the refusal, or an empty text. */
export interface RowCommands {
  edit: (key: string, text: string) => string;
  toggle: (key: string, bit: number) => void;
  revert: (key: string) => void;
  onReturnFocus: () => void;
}

export const DOT = "size-1.5 rounded-full bg-[var(--editor-accent)]";

export function NumberValue({ row, narrow, commands }: { row: SettingRow; narrow: boolean; commands: RowCommands }) {
  // The sentence of the last refusal; the field draws it under its `invalid:e`.
  const [refusal, setRefusal] = useState("");
  return (
    <EntryField
      label={row.unit ? `${row.name}, ${row.unit}` : row.name}
      description={row.changed ? changedText(row) : undefined}
      shown={fieldText(row)}
      mixed={false}
      suffix={row.kind === "number" && row.unit ? row.unit : undefined}
      width={narrow ? 120 : 152}
      gutter={row.unit.length > 4 ? 56 : undefined}
      messages={{ e: refusal }}
      onReturnFocus={commands.onReturnFocus}
      commitOnBlur
      inputMode="decimal"
      onSubmit={(text) => {
        const error = commands.edit(row.key, text.replace(/,/g, ""));
        if (error === "") return "committed";
        setRefusal(error);
        return "invalid:e";
      }}
    />
  );
}

function SwitchValue({ row, commands }: { row: SettingRow; commands: RowCommands }) {
  const on = Number(row.value) !== 0;
  const word = `${row.key}-word`;
  return (
    <button
      type="button"
      aria-pressed={on}
      aria-labelledby={`${row.key}-name ${word}`}
      className={`flex h-7 w-16 items-center justify-center rounded-[5px] border text-sm outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
        on
          ? "border-transparent bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
          : "border-[var(--field-border)] bg-[var(--panel-bg)] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
      }`}
      onClick={() => commands.toggle(row.key, 0)}
    >
      <span id={word}>{switchWord(row)}</span>
    </button>
  );
}

function MaskValue({ row, commands }: { row: SettingRow; commands: RowCommands }) {
  const bits = Number(row.value);
  return (
    <div role="group" aria-labelledby={`${row.key}-name`} className={`flex ${SEGMENT_STRIP}`}>
      {AXIS_LETTERS.slice(0, row.axes).map((letter, bit) => (
        <button
          key={letter}
          type="button"
          aria-pressed={(bits & (1 << bit)) !== 0}
          className={`${SEGMENT_ITEM} w-8 px-0 aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)]`}
          onClick={() => commands.toggle(row.key, bit)}
        >
          {letter}
        </button>
      ))}
    </div>
  );
}

/** One row: 32 px, a 12 px gutter for the dot, name, `$n`, the value, the revert slot. */
export function SettingRowView({
  row,
  narrow,
  commands,
}: {
  row: SettingRow;
  narrow: boolean;
  commands: RowCommands;
}) {
  const control = !row.editable ? (
    <span
      className={`text-right text-sm tabular-nums text-[var(--toolbar-icon)] ${row.unknown ? "text-[var(--panel-muted-fg)]" : ""}`}
    >
      {row.unknown ? "" : plainText(row)}
    </span>
  ) : row.kind === "switch" ? (
    <SwitchValue row={row} commands={commands} />
  ) : row.kind === "mask" ? (
    <MaskValue row={row} commands={commands} />
  ) : (
    <NumberValue row={row} narrow={narrow} commands={commands} />
  );
  const revertName = `Revert ${row.name} to ${row.was === null ? "not listed" : `${groupedValue(row.was)}${row.unit ? ` ${row.unit}` : ""}`}`;
  return (
    <li className="flex h-8 items-center gap-1" data-setting={row.key}>
      <span className="flex w-3 shrink-0 justify-center">{row.changed ? <span aria-hidden className={DOT} /> : null}</span>
      <span id={`${row.key}-name`} className={`min-w-0 truncate text-sm text-[var(--toolbar-icon)] ${row.invalid ? "text-[var(--field-invalid)]" : ""}`}>
        {row.name}
      </span>
      <span className="shrink-0 text-[11px] text-[var(--panel-muted-fg)]">{row.key}</span>
      <span className="ml-auto flex shrink-0 items-center justify-end">{control}</span>
      <span className="flex w-6 shrink-0 justify-center">
        {row.changed && row.editable ? (
          <Tooltip side="left" content={revertName}>
            <button
              type="button"
              aria-label={revertName}
              className={iconButtonClass("plain", 24)}
              onClick={() => commands.revert(row.key)}
            >
              <Undo2 {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </span>
    </li>
  );
}
