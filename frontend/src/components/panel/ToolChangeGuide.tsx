// The tool-change guide of the Operations tab (`specs/3q0n` slice 7, `ux-notes.md` 11): the rows of
// the change the job stands in, each marked Automatic or You, from the connector's `Status.change`
// and the editor's one string table. A state list, not a hint label: no text that is not a row's
// own, a failure's or a button's. Nothing pops open; nothing says a fact the controller did not
// report (S7-C15).
import { Check, Circle, LoaderCircle, Play, RotateCcw, TriangleAlert, ArrowDownToLine } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";

import { ToolChangeToggle } from "@/components/toolChange/ToolChangeToggle";
import { SECTION_HEADING } from "@/components/ui/looks";
import { Button } from "@/components/ui/button";
import { SMALL } from "@/components/workbench/machineStyles";
import { type GuideView } from "@/lib/connectorText";
import { CONFIRM_GUARD_MS } from "@/lib/jobList";
import { type GuideRow, type RowText, guideHeading, guideRows, retryable } from "@/lib/toolChange";
import { cnc_tool_change_failure_json, cnc_tool_change_strings_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

interface Props {
  view: GuideView;
  /** How many changes the job holds, when known. */
  of: number | null;
  /** An owner works the rows; a member sees them read-only (S7-C20). */
  owner: boolean;
  /** Presses of the rows: Confirm of a You row, Measure and Release (the Resume), Retry probe. */
  onConfirm: (row: string) => void;
  onRetry: () => void;
  /** Whether a press may go out now (no other command is in flight). */
  idle: boolean;
}

/** The chip names (`ux-notes.md` 11.4): the accessible name of "You" is "You confirm". */
const CHIP_NAME = { Automatic: "Automatic", You: "You confirm" } as const;

function strings(): RowText[] {
  try {
    return JSON.parse(cnc_tool_change_strings_json()) as RowText[];
  } catch {
    return [];
  }
}

function failureLines(view: GuideView): string[] {
  if (!view.failure) return [];
  try {
    return JSON.parse(cnc_tool_change_failure_json(JSON.stringify(view.failure))) as string[];
  } catch {
    return [];
  }
}

function Lead({ row }: { row: GuideRow }) {
  if (row.state === "failed") return <TriangleAlert {...SMALL} size={16} className="text-[var(--destructive)]" />;
  if (row.state === "done" || row.state === "confirmed") return <Check {...SMALL} size={16} className="text-[var(--toolbar-icon)]" />;
  if (!row.current) return <Circle {...SMALL} className="text-[var(--panel-muted-fg)]" />;
  if (row.chip === "You") return <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />;
  return <LoaderCircle {...SMALL} size={16} className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />;
}

function stateWord(row: GuideRow): string {
  if (row.state === "failed") return "failed";
  if (row.state === "confirmed") return "confirmed";
  if (row.state === "done") return "done";
  return row.current && row.chip === "You" && row.button !== null ? "waiting for you" : "waiting";
}

const BUTTONS = {
  confirm: { icon: Check, text: "Confirm" },
  measure: { icon: ArrowDownToLine, text: "Measure" },
  release: { icon: Play, text: "Release" },
  continue: { icon: Play, text: "Confirm and continue" },
} as const;

/** A press goes out only once the button has been in the tree for `CONFIRM_GUARD_MS`, so a double
 * press never confirms two rows. */
function RowButton({ row, onPress, idle }: { row: GuideRow; onPress: () => void; idle: boolean }) {
  // The button is in the tree only while its row is current, so the guard counts from its
  // appearance.
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setArmed(true), CONFIRM_GUARD_MS);
    return () => clearTimeout(timer);
  }, []);
  if (row.button === null) return null;
  const { icon, text } = BUTTONS[row.button];
  return (
    <Button
      variant="primary"
      size="bar"
      icon={icon}
      className="mt-1 self-start"
      aria-label={`${text}: ${row.label}`}
      aria-disabled={!idle}
      onClick={() => {
        if (armed && idle) onPress();
      }}
    >
      {text}
    </Button>
  );
}

export function ToolChangeGuide({ view, of, owner, onConfirm, onRetry, idle }: Props) {
  const table = useMemo(() => strings(), []);
  const rows = guideRows(view, table, owner);
  const { title, tool } = guideHeading(view, of);
  const heading = useId();
  const failure = failureLines(view);
  const list = useRef<HTMLOListElement>(null);
  return (
    <section aria-labelledby={heading} className="flex flex-col gap-1" data-tool-change>
      <div className="flex items-baseline gap-1.5">
        <h4 id={heading} className={SECTION_HEADING}>
          {title}
        </h4>
        <span className="text-xs text-[var(--panel-muted-fg)]">{tool}</span>
        <ToolChangeToggle className="ml-auto" />
      </div>
      <ol ref={list} tabIndex={-1} aria-label={`${title} steps`} className="flex flex-col gap-1">
        {rows.map((row) => (
          <li
            key={row.row}
            aria-current={row.current ? "step" : undefined}
            data-row={row.row}
            data-state={row.state}
            className={`flex flex-col px-1 ${row.current ? "bg-[var(--value-fill)]" : ""}`}
          >
            <div className="flex items-center gap-2 text-sm text-[var(--toolbar-icon)]">
              <span className="flex w-5 shrink-0 justify-center">
                <Lead row={row} />
              </span>
              <span className={row.state === "failed" ? "text-[var(--destructive)]" : ""}>{row.label}</span>
              <span className="grow" />
              {row.state === "confirmed" ? <span className="text-[11px] text-[var(--panel-muted-fg)]">confirmed</span> : null}
              <span
                aria-label={CHIP_NAME[row.chip]}
                className={`rounded border px-1.5 text-[11px] ${
                  row.chip === "You"
                    ? "border-[var(--toolbar-icon)] font-semibold text-[var(--toolbar-icon)]"
                    : "border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] text-[var(--panel-muted-fg)]"
                }`}
              >
                {row.chip}
              </span>
              <span className="sr-only">{stateWord(row)}</span>
            </div>
            {row.current && row.chip === "You" && row.button === null && !owner && view.offered ? (
              <span className="pl-7 text-[11px] text-[var(--panel-muted-fg)]">Waiting for an owner</span>
            ) : null}
            {row.button !== null ? (
              <div className="pl-7">
                <RowButton
                  row={row}
                  idle={idle}
                  onPress={() => {
                    onConfirm(row.row);
                  }}
                />
              </div>
            ) : null}
          </li>
        ))}
      </ol>
      {failure.length > 0 ? (
        <div className="flex flex-col gap-0.5 pl-1 text-xs" data-line-failure>
          <p className="flex items-start gap-1 text-[var(--destructive)]">
            <TriangleAlert {...SMALL} className="mt-0.5 shrink-0" />
            <span>{failure[0]}</span>
          </p>
          <p className="text-[var(--toolbar-icon)]">{failure[1]}</p>
          {owner && retryable(view) ? (
            <Button variant="secondary" size="bar" icon={RotateCcw} className="self-start" onClick={onRetry} aria-label="Retry probe">
              Retry probe
            </Button>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
