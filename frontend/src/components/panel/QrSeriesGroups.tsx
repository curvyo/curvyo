import { ChevronLeft, ChevronRight, FileInput, LoaderCircle, RefreshCw, Table2, TriangleAlert, Type } from "lucide-react";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";

import { ValueField } from "@/components/panel/ValueField";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { SECTION_HEADING, SMALL_GLYPH } from "@/components/ui/looks";
import { NumberField } from "@/components/ui/number-field";
import { TextField } from "@/components/ui/text-field";
import { type ToggleOption, ToggleGroup } from "@/components/ui/toggle-group";
import { ToggleButton } from "@/components/ui/toggle-button";
import { useDraftField } from "@/hooks/useDraftField";
import type { GeneratorBlockApi, SeriesApi } from "@/hooks/useGenerators";
import {
  COLUMNS,
  LABEL_SIZE,
  PITCH,
  type QrSeries,
  type SeriesCell,
  type SeriesNumber,
  type SeriesSource,
  numberAt,
  numberText,
  parseCounterNumber,
  parseNumber,
  positionOfNumber,
  stepNumber,
} from "@/lib/qrSeries";

/** The sentence of a refusal under the control that caused it (validation chip look, 8 s). */
function Refusal({ text }: { text: string }) {
  return (
    <p role="alert" className="m-0 flex w-[244px] items-start gap-1 text-xs text-[var(--field-invalid)]" data-series-refusal>
      <TriangleAlert {...SMALL_GLYPH} className="mt-[2px] shrink-0" aria-hidden="true" />
      <span>{text}</span>
    </p>
  );
}

function Muted({ children, mono = false }: { children: ReactNode; mono?: boolean }) {
  return <p className={`m-0 w-[244px] text-xs text-[var(--panel-muted-fg)] select-text ${mono ? "font-mono" : ""}`}>{children}</p>;
}

/**
 * A Value field of the Layout group: the number follows the drag, the keys and the wheel (`ValueField`
 * calls `useSliderWheel`), one step when the gesture ends. A read-only field is `ReadOnlyNumber`.
 */
function SeriesValue({
  label,
  name,
  field,
  value,
  automatic = false,
  onCommit,
  onReset,
  onReturnFocus,
}: {
  label: string;
  name: string;
  field: SeriesNumber;
  value: number;
  /** The value is worked out (Pitch): shown in the automatic look, a typed value leaves it. */
  automatic?: boolean;
  onCommit: (value: number) => void;
  onReset?: () => void;
  onReturnFocus: () => void;
}) {
  const pending = useRef<number | null>(null);
  const commit = () => {
    const next = pending.current;
    pending.current = null;
    if (next !== null) {
      onCommit(next);
    }
  };
  const bar = positionOfNumber(field, value);
  return (
    <div onKeyUp={commit}>
      <ValueField
        label={label}
        name={name}
        text={numberText(field, value)}
        bar={bar}
        dragBase={bar}
        mixed={false}
        muted={automatic}
        resettable={onReset !== undefined && !automatic}
        unit={field.unit}
        valueNow={value}
        unitWords={field.unitWords}
        valueMin={field.min}
        valueMax={field.max}
        defaultText={automatic ? "automatic" : numberText(field, value)}
        messages={{ number: "Enter a number" }}
        onPreview={(p, grid) => {
          pending.current = numberAt(field, p, grid);
        }}
        onSettle={commit}
        onStep={(steps, grid) => {
          pending.current = stepNumber(field, pending.current ?? value, steps, grid);
        }}
        onReset={() => onReset?.()}
        onCancel={() => {
          pending.current = null;
        }}
        onSubmit={(text) => {
          const parsed = parseNumber(field, text);
          if (parsed === null) {
            return "invalid:number";
          }
          onCommit(parsed);
          return "committed";
        }}
        onReturnFocus={() => {
          commit();
          onReturnFocus();
        }}
      />
    </div>
  );
}

/** A derived number (Rows): the derived look, `aria-readonly`, no drag, no wheel (UX notes 16.9). */
function ReadOnlyNumber({ label, value, unit, why }: { label: string; value: string; unit?: string; why: string }) {
  return (
    <NumberField
      label={label}
      unit={unit}
      value={value}
      readOnly
      aria-readonly="true"
      aria-label={`${label}, ${value}${unit ? ` ${unit}` : ""}, derived`}
      title={why}
      width={244}
      largeUnit
      inputClassName="text-[var(--field-derived-fg)]"
      onChange={() => {}}
    />
  );
}

/**
 * A Counter field: a plain Number field (no track, no wheel) with a local draft, written when it is left,
 * on Enter and after a pause in typing; a text that is not a whole number is marked and never written.
 */
function CounterField({
  label,
  value,
  width,
  onCommit,
}: {
  label: string;
  value: number;
  width: number;
  onCommit: (value: number) => string;
}) {
  const [invalid, setInvalid] = useState(false);
  const { draft, type, finish, revert } = useDraftField(String(value), (text) => {
    const parsed = parseCounterNumber(text);
    setInvalid(parsed === null);
    if (parsed !== null) {
      onCommit(parsed);
    }
  });
  return (
    <NumberField
      label={label}
      width={width}
      value={draft}
      invalid={invalid}
      aria-label={`Counter ${label.toLowerCase()}`}
      onChange={(event) => type(event.target.value)}
      onBlur={finish}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          finish();
        } else if (event.key === "Escape") {
          setInvalid(false);
          revert();
        } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
          event.preventDefault();
          const base = parseCounterNumber(draft) ?? value;
          type(String(base + (event.key === "ArrowUp" ? 1 : -1) * (event.shiftKey ? 10 : 1)));
        }
      }}
    />
  );
}

/**
 * A one-line text setting (Prefix, Suffix, Date, label text) with a local draft, written when it is left,
 * on Enter and after a pause in typing.
 */
function LineSetting({
  label,
  value,
  placeholder,
  onCommit,
  mono = false,
}: {
  label: string;
  value: string;
  placeholder?: string;
  onCommit: (text: string) => string;
  mono?: boolean;
}) {
  const [problem, setProblem] = useState("");
  const { draft, type, finish, revert } = useDraftField(value, (text) => setProblem(onCommit(text)));
  return (
    <div className="flex flex-col gap-1">
      <TextField
        aria-label={label}
        placeholder={placeholder ?? label}
        value={draft}
        mono={mono}
        invalid={problem !== ""}
        className="w-[244px]"
        onChange={(event) => type(event.target.value)}
        onBlur={finish}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            finish();
          } else if (event.key === "Escape") {
            revert();
          }
        }}
      />
      {problem !== "" ? <Refusal text={problem} /> : null}
    </div>
  );
}

/** The code of one row on white, 72 x 72 px (the strip's cell and the stepper's picture). */
function CodeTile({ cell, size }: { cell: SeriesCell; size: number }) {
  if (cell.error || cell.d === null) {
    return (
      <span
        aria-hidden
        className="flex items-center justify-center rounded-[3px] border border-dashed border-[var(--destructive)] text-[var(--destructive)]"
        style={{ width: size, height: size }}
      >
        <TriangleAlert size={16} aria-hidden />
      </span>
    );
  }
  const side = Math.max(cell.width ?? 1, cell.height ?? 1);
  return (
    <svg aria-hidden width={size} height={size} viewBox={`0 0 ${side} ${side}`} className="bg-white" data-series-tile>
      <path d={cell.d} fill="black" fillRule="nonzero" />
    </svg>
  );
}

/** The Batch preview: the strip of up to six rows and the stepper to look at any row (UX notes 16.7). */
function BatchPreview({ series, api }: { series: QrSeries; api: SeriesApi }) {
  const preview = series.preview;
  const [chosen, setChosen] = useState<number | null>(null);
  const [typed, setTyped] = useState<string | null>(null);
  const strip = useRef<HTMLDivElement>(null);
  const caption = useId();
  if (!preview || preview.cells.length === 0) {
    return <Muted>No rows.</Muted>;
  }
  const shown = preview.shown ?? preview.cells.find((cell) => cell.row === chosen) ?? null;
  const at = Math.max(0, preview.cells.findIndex((cell) => cell.row === (shown?.row ?? chosen)));
  const choose = (row: number) => {
    setChosen(row);
    api.setRow(row);
  };
  const move = (to: number) => {
    const cell = preview.cells[Math.min(preview.cells.length - 1, Math.max(0, to))];
    choose(cell.row);
    strip.current?.querySelector<HTMLElement>(`[data-row="${cell.row}"]`)?.focus();
  };
  const step = (delta: number) => {
    if (shown) {
      api.setRow(Math.max(1, shown.row + delta));
      setChosen(Math.max(1, shown.row + delta));
    }
  };
  return (
    <div className="flex flex-col gap-2" data-series-preview>
      <div
        ref={strip}
        role="listbox"
        aria-label="Batch preview"
        aria-describedby={caption}
        className="flex w-[244px] flex-wrap gap-2"
        onKeyDown={(event) => {
          const keys: Record<string, number> = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: preview.cells.length - 1 };
          if (event.key in keys) {
            event.preventDefault();
            move(keys[event.key]);
          }
        }}
      >
        {preview.cells.map((cell, index) => (
          <button
            key={cell.row}
            type="button"
            role="option"
            data-row={cell.row}
            aria-selected={cell.row === (shown?.row ?? chosen)}
            tabIndex={index === at ? 0 : -1}
            onClick={() => choose(cell.row)}
            className={`flex h-24 w-[76px] flex-col items-center gap-1 rounded-[5px] p-0.5 outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
              cell.row === (shown?.row ?? chosen) ? "bg-[var(--editor-accent-hover)]" : ""
            }`}
          >
            <CodeTile cell={cell} size={72} />
            <span className="text-xs" style={{ color: cell.error ? "var(--field-invalid)" : "var(--panel-muted-fg)" }}>
              Row {cell.row}
            </span>
          </button>
        ))}
      </div>
      <p id={caption} className="sr-only">
        First, middle and last row, then the rows with an error.
      </p>
      {shown ? (
        <>
          <div className="flex w-[244px] items-center gap-1">
            <span className="text-sm text-[var(--toolbar-icon)]">Row</span>
            <NumberField
              width={80}
              value={typed ?? String(shown.row)}
              aria-label="Row of the preview"
              onChange={(event) => setTyped(event.target.value)}
              onBlur={() => setTyped(null)}
              onKeyDown={(event) => {
                if (event.key === "Enter" && typed !== null) {
                  const number = Number(typed);
                  if (Number.isInteger(number) && number >= 1) {
                    choose(number);
                  }
                  setTyped(null);
                }
              }}
            />
            <span className="flex-1 text-sm text-[var(--toolbar-icon)]">of {preview.count}</span>
            <IconButton icon={ChevronLeft} size={24} aria-label="Previous row" onClick={() => step(-1)} />
            <IconButton icon={ChevronRight} size={24} aria-label="Next row" onClick={() => step(1)} />
          </div>
          {shown.error ? (
            <Refusal text={shown.sentence ?? "This row cannot be encoded."} />
          ) : (
            <pre
              tabIndex={0}
              aria-label={`Payload of row ${shown.row}`}
              className="m-0 box-border w-[244px] overflow-x-hidden rounded-[5px] bg-[var(--tile-bg)] p-2 font-mono text-xs leading-4 whitespace-pre-wrap text-black select-text [overflow-wrap:anywhere]"
            >
              {shown.payload?.masked ?? shown.payload?.text ?? ""}
            </pre>
          )}
        </>
      ) : null}
    </div>
  );
}

const SOURCES: ToggleOption<SeriesSource>[] = [
  { value: "none", label: "Source None", tooltip: "One code", icon: <span className="text-sm">None</span> },
  { value: "counter", label: "Source Counter", tooltip: "A series from a counter", icon: <span className="text-sm">Counter</span> },
  { value: "table", label: "Source Table", tooltip: "A series from a CSV or TSV table", icon: <span className="text-sm">Table</span> },
];

/**
 * The Data group of a QR code (`specs/0170-qr-studio` slice 5, UX notes 16.2 to 16.7): Source, the
 * counter or the table, the date, the pre-flight lines and the Batch preview. The words are Rust's.
 */
export function QrDataGroup({ api, onReturnFocus }: { api: GeneratorBlockApi; onReturnFocus: () => void }) {
  const series = api.view?.series ?? null;
  const [refusal, setRefusal] = useState("");
  const [tableProblem, setTableProblem] = useState("");
  const picker = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (refusal === "") {
      return undefined;
    }
    const timer = window.setTimeout(() => setRefusal(""), 8000);
    return () => window.clearTimeout(timer);
  }, [refusal]);
  if (!series || api.view?.pending) {
    return null;
  }
  const { series: sapi } = api;
  const write = (field: string, value: unknown): string => {
    const answer = sapi.setValue(field, value);
    setRefusal(answer);
    return answer;
  };
  const load = async (file: File | null, reload: boolean) => {
    setTableProblem(await sapi.loadTable(file, reload));
  };
  const counter = series.counter;
  return (
    <section className="flex flex-col gap-2" data-series-data aria-busy={sapi.busy}>
      <h3 className={SECTION_HEADING}>Data</h3>
      <ToggleGroup
        label="Source"
        options={SOURCES}
        value={series.source}
        onChange={(source) => write("source", source)}
        itemWidth={80}
        onReturnFocus={onReturnFocus}
      />
      {refusal !== "" ? <Refusal text={refusal} /> : null}
      {series.source === "none" ? null : sapi.busy ? (
        <p role="status" className="m-0 flex items-center gap-1 text-xs text-[var(--toolbar-icon)]">
          <LoaderCircle {...SMALL_GLYPH} className="motion-safe:animate-spin" aria-hidden="true" />
          Loading table{"…"}
        </p>
      ) : null}
      {series.source === "none" ? null : (
        <div className="flex flex-col gap-2" inert={sapi.busy}>
          {series.source === "counter" && counter ? (
            <>
              <div className="flex gap-1">
                <CounterField label="Start" width={120} value={counter.start} onCommit={(v) => write("counter_start", v)} />
                <CounterField label="End" width={120} value={counter.end} onCommit={(v) => write("counter_end", v)} />
              </div>
              <CounterField label="Step" width={120} value={counter.step} onCommit={(v) => write("counter_step", v)} />
              <CounterField label="Digits" width={120} value={counter.digits} onCommit={(v) => write("counter_digits", v)} />
              <LineSetting label="Prefix" value={counter.prefix} onCommit={(text) => write("counter_prefix", text)} />
              <LineSetting label="Suffix" value={counter.suffix} onCommit={(text) => write("counter_suffix", text)} />
              {counter.error ? <Refusal text={counter.error} /> : counter.line ? <Muted>{counter.line}</Muted> : null}
            </>
          ) : null}
          {series.source === "table" ? (
            <>
              <input
                ref={picker}
                type="file"
                accept=".csv,.tsv,.txt,text/csv,text/tab-separated-values,text/plain"
                className="sr-only"
                tabIndex={-1}
                aria-hidden
                onChange={(event) => {
                  const file = event.target.files?.[0] ?? null;
                  event.target.value = "";
                  if (file) {
                    void load(file, false);
                  }
                }}
              />
              {series.table ? (
                <>
                  <div className="flex h-7 w-[244px] items-center gap-1">
                    <Table2 {...SMALL_GLYPH} aria-hidden="true" />
                    <span className="min-w-0 flex-1 truncate text-sm text-[var(--toolbar-icon)]" title={series.table.name}>
                      {series.table.name}
                    </span>
                    <IconButton
                      icon={RefreshCw}
                      size={24}
                      aria-label="Reload table"
                      title="Reload table"
                      onClick={() => (sapi.hasFile ? void load(null, true) : picker.current?.click())}
                    />
                    <IconButton icon={FileInput} size={24} aria-label="Load another table" title="Load another table…" onClick={() => picker.current?.click()} />
                  </div>
                  {series.table.missing ? (
                    <Refusal text="The table is missing from this file" />
                  ) : (
                    <Muted>
                      {series.table.rows} rows, {series.table.columns.length} columns, {series.table.delimiter}
                    </Muted>
                  )}
                </>
              ) : (
                <Button icon={FileInput} className="min-w-[244px]" onClick={() => picker.current?.click()}>
                  Load table{"…"}
                </Button>
              )}
              {tableProblem !== "" ? <Refusal text={tableProblem} /> : null}
              {series.table && !series.table.missing ? (
                <Muted mono>Placeholders: {series.names.map((name) => `{${name}}`).join(" ")}</Muted>
              ) : null}
            </>
          ) : null}
          <LineSetting label="Date" placeholder="2026-12-24" value={series.date ?? ""} onCommit={(text) => write("date", text === "" ? null : text)} />
          {series.templateProblems.map((problem, at) => (
            <Refusal key={`${problem.key}-${problem.entry}-${at}`} text={problem.sentence} />
          ))}
          {series.summary ? (
            <div className="flex flex-col gap-1" data-series-summary>
              <p role="status" className={`m-0 w-[244px] text-xs ${series.summary.allOk ? "text-[var(--toolbar-icon)]" : "text-[var(--field-invalid)]"}`}>
                {series.templateProblems.length > 0 ? "The template has an error; no row is built." : series.summary.text}
              </p>
              {series.summary.problems.map((line) => (
                <p key={line.row} className="m-0 w-[244px] text-xs text-[var(--field-invalid)]">
                  <button type="button" className="underline outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]" onClick={() => sapi.setRow(line.row)}>
                    Row {line.row}
                  </button>
                  {line.text.replace(/^Row \d+/, "")}
                </p>
              ))}
              {series.summary.more > 0 ? <Muted>and {series.summary.more} more</Muted> : null}
              {series.summary.duplicates ? <Muted>{series.summary.duplicates}</Muted> : null}
              {series.summary.shortRows.map((text) => (
                <Muted key={text}>{text}</Muted>
              ))}
              {series.summary.versions ? <Muted>{series.summary.versions}</Muted> : null}
            </div>
          ) : null}
          <BatchPreview series={series} api={sapi} />
        </div>
      )}
    </section>
  );
}

/** Size for all, under the Size group while a series runs (UX notes 16.8). */
export function QrSizeForAll({ api, onReturnFocus }: { api: GeneratorBlockApi; onReturnFocus: () => void }) {
  const size = api.view?.series?.size ?? null;
  if (!size) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1" data-series-size>
      <ToggleGroup
        label="Size for all"
        options={[
          { value: "largest", label: "Largest version", tooltip: "Every code has the version of the longest row", icon: <span className="text-sm">Largest version</span> },
          { value: "own", label: "Each by its own", tooltip: "Each code has its own version", icon: <span className="text-sm">Each by its own</span> },
        ]}
        value={size.rule}
        onChange={(rule) => api.series.setValue("size", rule)}
        itemWidth={122}
        onReturnFocus={onReturnFocus}
      />
      {size.line ? <Muted>{size.line}</Muted> : null}
    </div>
  );
}

/**
 * The Layout group of a QR series (UX notes 16.9): Columns, Rows (derived), Pitch x and y (automatic by
 * default), the label under each code and the work-area warning. The Value fields answer the wheel.
 */
export function QrLayoutGroup({ api, onReturnFocus }: { api: GeneratorBlockApi; onReturnFocus: () => void }) {
  const series = api.view?.series ?? null;
  const [refusal, setRefusal] = useState("");
  if (!series || series.source === "none" || !series.layout || api.view?.pending) {
    return null;
  }
  const layout = series.layout;
  const write = (field: string, value: unknown) => setRefusal(api.series.setValue(field, value));
  return (
    <section className="flex flex-col gap-2" data-series-layout>
      <h3 className={SECTION_HEADING}>Layout</h3>
      <SeriesValue
        label="Columns"
        name="Series columns"
        field={COLUMNS}
        value={layout.columns}
        onCommit={(value) => write("columns", value)}
        onReturnFocus={onReturnFocus}
      />
      <ReadOnlyNumber label="Rows" value={String(layout.rows)} why="Worked out from the number of codes and Columns" />
      <SeriesValue
        label="Pitch x"
        name="Series pitch x"
        field={PITCH}
        value={layout.pitchX}
        automatic={layout.pitchXAuto}
        onCommit={(value) => write("pitch_x", value)}
        onReset={() => write("pitch_x", null)}
        onReturnFocus={onReturnFocus}
      />
      <SeriesValue
        label="Pitch y"
        name="Series pitch y"
        field={PITCH}
        value={layout.pitchY}
        automatic={layout.pitchYAuto}
        onCommit={(value) => write("pitch_y", value)}
        onReset={() => write("pitch_y", null)}
        onReturnFocus={onReturnFocus}
      />
      <div className="flex h-7 items-center">
        <ToggleButton icon={Type} label="Label under the code" pressed={layout.label !== null} onPressedChange={(on) => write("label_on", on)} onReturnFocus={onReturnFocus} />
      </div>
      {layout.label ? (
        <>
          <LineSetting label="Label text" value={layout.label.text} mono onCommit={(text) => api.series.setValue("label_text", text)} />
          <SeriesValue
            label="Size"
            name="Series label size"
            field={LABEL_SIZE}
            value={layout.label.size}
            onCommit={(value) => write("label_size", value)}
            onReturnFocus={onReturnFocus}
          />
        </>
      ) : null}
      {layout.fitWarning ? (
        <p role="status" className="m-0 flex w-[244px] items-start gap-1 text-xs text-[var(--toolbar-icon)]">
          <TriangleAlert {...SMALL_GLYPH} className="mt-[2px] shrink-0" aria-hidden="true" />
          <span>{layout.fitWarning}</span>
        </p>
      ) : null}
      {refusal !== "" ? <Refusal text={refusal} /> : null}
    </section>
  );
}
