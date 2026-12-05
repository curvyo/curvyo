import { ChevronDown, ChevronRight, CircleCheck, CircleDashed, CircleMinus, CircleX, ScanSearch, TriangleAlert } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { useId, useRef, useState } from "react";

import { ValueField } from "@/components/panel/ValueField";
import { Button } from "@/components/ui/button";
import { SECTION_HEADING, SMALL_GLYPH } from "@/components/ui/looks";
import type { ScanApi } from "@/hooks/useGenerators";
import {
  CONDITION_FIELDS,
  type CheckState,
  type ConditionField,
  type QrChecks,
  STATE_WORD,
  type ScanConditions,
  type Statement,
  conditionCount,
  fieldAt,
  fieldParse,
  fieldPosition,
  fieldStep,
  fieldText,
  fieldValue,
  storedValue,
  zeroPosition,
} from "@/lib/qrChecks";

/** The glyph of a state (UX notes 15.2): glyph and word, never colour alone. */
const GLYPHS: Record<CheckState, LucideIcon> = {
  passed: CircleCheck,
  warning: TriangleAlert,
  failed: CircleX,
  not_run: CircleDashed,
  not_available: CircleMinus,
};

const MESSAGES = { number: "Enter a number" } as const;

/** One statement: the head row (glyph, name, state word) and its Why lines under the name. */
function StatementRow({ name, statement, busy = false }: { name: string; statement: Statement; busy?: boolean }) {
  const why = useId();
  // While a test runs the statement reads Not run with the Why "Testing..." (UX notes 15.4).
  const state: CheckState = busy ? "not_run" : statement.state;
  const lines = busy ? ["Testing…"] : statement.why.map((line) => line.text);
  const Glyph = GLYPHS[state];
  const colour = state === "failed" ? "var(--field-invalid)" : state === "not_run" || state === "not_available" ? "var(--panel-muted-fg)" : "var(--toolbar-icon)";
  return (
    <div role="group" aria-label={`${name}, ${STATE_WORD[state]}`} aria-describedby={why} className="flex w-[244px] flex-col" data-qr-check={name}>
      <div className="flex h-7 items-center gap-1">
        <Glyph {...SMALL_GLYPH} size={16} aria-hidden style={{ color: colour }} />
        <span className="flex-1 text-sm text-[var(--toolbar-icon)]">{name}</span>
        <span className="text-xs" style={{ color: colour }}>
          {STATE_WORD[state]}
        </span>
      </div>
      <div id={why} className="flex flex-col gap-1 pl-5">
        {lines.map((text, at) => (
          <p key={at} className="m-0 text-xs text-[var(--panel-muted-fg)]">
            {text}
          </p>
        ))}
      </div>
    </div>
  );
}

/** One condition: a Value field (it answers the wheel by `useSliderWheel` itself), 0 is off. */
function ConditionRow({
  field,
  conditions,
  scan,
  onReturnFocus,
}: {
  field: ConditionField;
  conditions: ScanConditions;
  scan: ScanApi;
  onReturnFocus: () => void;
}) {
  const shown = fieldValue(field, conditions[field.key]);
  // The value of the last drag or key tick, written once when the gesture ends.
  const pending = useRef<number | null>(null);
  const write = (value: number) => scan.setConditions({ ...conditions, [field.key]: storedValue(field, value) });
  const commit = () => {
    const value = pending.current;
    pending.current = null;
    if (value !== null) {
      write(value);
    }
  };
  const bar = Math.min(1, Math.max(0, fieldPosition(field, shown)));
  const zero = zeroPosition(field);
  return (
    <div onKeyUp={commit}>
      <ValueField
        label={field.label}
        name={`Decoder test ${field.label.toLowerCase()}`}
        text={fieldText(field, shown)}
        bar={bar}
        barFrom={zero ?? 0}
        zero={zero}
        dragBase={bar}
        mixed={false}
        resettable={shown !== field.off}
        muted={shown === field.off}
        unit={shown === field.off ? "" : field.unit}
        valueNow={shown}
        unitWords={field.unitWords}
        valueMin={field.min}
        valueMax={field.max}
        defaultText="Off"
        messages={MESSAGES}
        onPreview={(p, grid) => {
          pending.current = fieldAt(field, p, grid);
        }}
        onSettle={commit}
        onStep={(steps, grid) => {
          const next = fieldStep(field, pending.current ?? shown, steps, grid);
          pending.current = next;
        }}
        onReset={() => write(field.off)}
        onCancel={() => {
          pending.current = null;
        }}
        onSubmit={(text) => {
          const number = fieldParse(text);
          if (number === null) {
            return "invalid:number";
          }
          write(text.trim().toLowerCase() === "off" ? field.off : number);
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

/** A disclosure row of the Encoded content look: chevron, label, a muted word at the right. */
function Disclosure({ label, note, open, onToggle, panel }: { label: string; note?: string; open: boolean; onToggle: () => void; panel: string }) {
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <button
      type="button"
      aria-expanded={open}
      aria-controls={panel}
      onClick={onToggle}
      className="flex h-7 w-[244px] items-center gap-1 rounded-[5px] text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
    >
      <Chevron {...SMALL_GLYPH} aria-hidden="true" />
      <span className="flex-1 text-left">{label}</span>
      {note ? <span className="text-xs text-[var(--panel-muted-fg)]">{note}</span> : null}
    </button>
  );
}

/**
 * The Checks group of a QR code (`specs/0170-qr-studio` slice 4, UX notes section 15): Encoding valid,
 * the Decoder test with Run decoder test and its Conditions and Fit for the chosen manufacturing. The three statements are never merged: no total, no summary glyph. The words are Rust's.
 */
export function QrChecksGroup({ checks, scan, onReturnFocus }: { checks: QrChecks; scan: ScanApi; onReturnFocus: () => void }) {
  const [conditionsOpen, setConditionsOpen] = useState(false);
  const [decodedOpen, setDecodedOpen] = useState(false);
  const conditionsPanel = useId();
  const decodedPanel = useId();
  const decodedText = checks.decodedMasked ?? checks.decoded;
  return (
    <section className="flex flex-col gap-2" data-qr-checks>
      <h3 className={SECTION_HEADING}>Checks</h3>
      <StatementRow name="Encoding valid" statement={checks.encoding} />
      <StatementRow name="Decoder test" statement={checks.decoder} busy={scan.busy} />
      <Button
        icon={ScanSearch}
        busy={scan.busy}
        aria-busy={scan.busy}
        data-qr-run-decoder
        className="min-w-[244px]"
        onClick={() => {
          scan.run();
        }}
      >
        {scan.busy ? "Testing…" : "Run decoder test"}
      </Button>
      {decodedText !== null && !scan.busy ? (
        <>
          <Disclosure label="Decoded text" open={decodedOpen} onToggle={() => setDecodedOpen(!decodedOpen)} panel={decodedPanel} />
          {decodedOpen ? (
            <pre
              id={decodedPanel}
              data-qr-decoded
              tabIndex={0}
              aria-label="Decoded text"
              className="m-0 box-border w-[244px] overflow-x-hidden rounded-[5px] bg-[var(--tile-bg)] p-2 font-mono text-xs leading-4 whitespace-pre-wrap text-black select-text [overflow-wrap:anywhere]"
            >
              {decodedText}
            </pre>
          ) : null}
        </>
      ) : null}
      <Disclosure
        label="Conditions"
        note={conditionCount(checks.conditions)}
        open={conditionsOpen}
        onToggle={() => setConditionsOpen(!conditionsOpen)}
        panel={conditionsPanel}
      />
      {conditionsOpen ? (
        <div id={conditionsPanel} className="flex flex-col gap-2">
          {CONDITION_FIELDS.map((field) => (
            <ConditionRow key={field.key} field={field} conditions={checks.conditions} scan={scan} onReturnFocus={onReturnFocus} />
          ))}
        </div>
      ) : null}
      <StatementRow name="Fit for the chosen manufacturing" statement={checks.manufacturing} />
    </section>
  );
}
