import { ChevronDown, ChevronRight, House, Network } from "lucide-react";
import { type ReactNode, useId, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { ToggleButton } from "@/components/ui/toggle-button";
import {
  type Form,
  type Issue,
  LOG_LEVELS,
  type LogLevel,
  advancedChanged,
  formatCount,
  parseCount,
  rangeText,
} from "@/lib/connectorLaunch";

export const TEXT_BUTTON =
  "flex h-7 items-center gap-1 rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_40%,transparent)] px-2 text-xs text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9";

/** Whether the Advanced fold is open: kept for the app session, not stored (UX notes section 8). */
let advancedOpen = false;

interface NumberRowProps {
  label: string;
  value: number;
  width: 112 | 228;
  issue: Issue;
  min: number;
  max: number;
  unit?: string;
  thousands?: boolean;
  onValue: (value: number) => void;
  onRefused: (issue: Issue, refused: boolean) => void;
}

/** A whole-number field: a refused value stays in place with its range, the old value stays
 * committed, and Start waits for a fix (criteria 8 and 23). */
function NumberRow({ label, value, width, issue, min, max, unit, thousands, onValue, onRefused }: NumberRowProps) {
  return (
    <EntryField
      label={unit ? `${label}, ${unit === "s" ? "seconds" : unit}` : label}
      prefix={label}
      shown={thousands ? formatCount(value) : String(value)}
      mixed={false}
      suffix={unit}
      width={width}
      inputMode="decimal"
      commitOnBlur
      onSubmit={(text) => {
        const parsed = parseCount(text);
        if (parsed === null || parsed < min || parsed > max) {
          onRefused(issue, true);
          return "invalid:field";
        }
        onRefused(issue, false);
        if (parsed === value) return "unchanged";
        onValue(parsed);
        return "committed";
      }}
      onClose={() => onRefused(issue, false)}
      messages={{ field: rangeText(issue) }}
      onReturnFocus={() => {}}
    />
  );
}

interface RowsProps {
  form: Form;
  onForm: (next: Form) => void;
  onListenPort: (port: number) => void;
  onRefused: (issue: Issue, refused: boolean) => void;
  /** The Serial port row of this form (a pick with Detect ports, or the browser's pair). */
  serial: ReactNode;
}

/** The setting rows of both forms (UX notes sections 7 and 8): Listen port, Reachable, the serial
 * row it is given, Baud rate, Require Home and the Advanced fold. */
export function ProgramRows({ form, onForm, onListenPort, onRefused, serial }: RowsProps) {
  const [open, setOpen] = useState(advancedOpen);
  const regionId = useId();
  const changed = advancedChanged(form);
  const fake = form.controller === "fake";
  return (
    <div className="flex flex-col gap-1">
      <div className="flex items-start gap-1">
        <NumberRow
          label="Listen port"
          value={form.listenPort}
          width={112}
          issue="listenPort"
          min={1}
          max={65_535}
          onValue={onListenPort}
          onRefused={onRefused}
        />
        <ToggleButton
          look="icon"
          icon={Network}
          label="Reachable from other computers"
          tooltip="Reachable from other computers"
          pressed={form.reachable}
          onPressedChange={(reachable) => onForm({ ...form, reachable })}
        />
      </div>
      {serial}
      {fake ? null : (
        <NumberRow
          label="Baud rate"
          value={form.baud}
          width={228}
          issue="baud"
          min={1}
          max={4_000_000}
          thousands
          onValue={(baud) => onForm({ ...form, baud })}
          onRefused={onRefused}
        />
      )}
      <ToggleButton
        icon={House}
        label="Require Home before a job"
        pressed={form.requireHome}
        onPressedChange={(requireHome) => onForm({ ...form, requireHome })}
      />
      <button
        type="button"
        aria-expanded={open}
        aria-controls={regionId}
        aria-description={changed.length > 0 && !open ? `Changed: ${changed.join(", ")}` : undefined}
        className="flex h-7 items-center gap-1 text-[11px] font-semibold text-[var(--panel-muted-fg)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9"
        onClick={() => {
          advancedOpen = !open;
          setOpen(!open);
        }}
      >
        {open ? <ChevronDown size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : <ChevronRight size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />}
        Advanced
        {changed.length > 0 && !open ? (
          <span aria-hidden className="size-1.5 rounded-full bg-[var(--editor-accent)] ring-1 ring-[var(--panel-bg)]" />
        ) : null}
      </button>
      {open ? (
        <div id={regionId} className="flex flex-col gap-1">
          {fake ? null : (
            <NumberRow
              label="Homing timeout"
              value={form.homingTimeout}
              width={228}
              issue="homingTimeout"
              min={10}
              max={3600}
              unit="s"
              onValue={(homingTimeout) => onForm({ ...form, homingTimeout })}
              onRefused={onRefused}
            />
          )}
          <InlinePickList
            label={`Log level: ${LOG_LEVELS.find((l) => l.id === form.logLevel)?.name ?? "Info"}`}
            className={`${TEXT_BUTTON} w-[228px] justify-between`}
            rows={LOG_LEVELS.map((l) => ({ id: l.id, name: l.name, detail: "" }))}
            onPick={(id) => onForm({ ...form, logLevel: id as LogLevel })}
          />
        </div>
      ) : null}
    </div>
  );
}
