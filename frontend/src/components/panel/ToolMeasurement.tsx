// The rows of a new tool's measurement, in the tool-change guide's place in the footer
// (`specs/x0k2-continue-job` ux-notes 8, 11, X17): the guide's row look under the heading "Tool
// measurement". The rows are the flow's app state; a button here does what the bar's does.
import { ArrowDownToLine, Check, Circle, LoaderCircle, RotateCcw, TriangleAlert } from "lucide-react";

import { greyed, useGuard } from "@/components/ContinueSteps";
import { Button } from "@/components/ui/button";
import { SECTION_HEADING } from "@/components/ui/looks";
import { SMALL } from "@/components/workbench/machineStyles";
import { continueFlow, useContinueFlow } from "@/lib/continueFlow";
import { type ToolRowDef, isMeasured, rowButtonText, rowStateWord, toolRows } from "@/lib/continueTool";

const CHIP_NAME = { Automatic: "Automatic", You: "You confirm" } as const;

/** The current row's button: the bar's, with the same name, glyph and 400 ms guard (one command, two places). */
function RowButton({ row, failure, measuring, cause }: { row: ToolRowDef; failure: string | null; measuring: boolean; cause: string | null }) {
  const guarded = useGuard(`${row.row}|${failure ?? ""}`);
  const look = rowButtonText(row, failure);
  return (
    <Button
      variant="primary"
      size="bar"
      icon={look.retry ? RotateCcw : row.button === "Measure" ? ArrowDownToLine : Check}
      className="mt-1 self-start"
      busy={measuring}
      aria-label={look.retry ? "Retry probe" : `${row.button}: ${row.label}`}
      {...(cause === null ? { "aria-disabled": measuring || undefined } : greyed(look.text, cause))}
      onClick={(event) => {
        if (cause === null && !measuring && guarded(event)) continueFlow.pressRow(row.row);
      }}
    >
      {look.text}
    </Button>
  );
}

/** `cause` is why the buttons wait ("Connection lost", "Machine is moving"), `null` when they press. */
export function ToolMeasurement({ profileId, cause }: { profileId: string; cause: string | null }) {
  const flow = useContinueFlow();
  if (flow === null || flow.profileId !== profileId || !flow.mill || !flow.tool.pressed) return null;
  const run = flow.tool;
  const rows = toolRows(run.scenario);
  return (
    <section aria-label="Tool measurement" className="flex flex-col gap-1" data-tool-measurement>
      <h4 className={SECTION_HEADING}>Tool measurement</h4>
      <ol aria-label="Tool measurement steps" className="flex flex-col gap-1">
        {rows.map((row, i) => {
          const state = rowStateWord(i, run);
          const current = i === run.done && !isMeasured(run);
          return (
            <li key={row.row} aria-current={current ? "step" : undefined} data-row={row.row} data-state={state} className={`flex flex-col px-1 ${current ? "bg-[var(--value-fill)]" : ""}`}>
              <div className="flex items-center gap-2 text-sm text-[var(--toolbar-icon)]">
                <span className="flex w-5 shrink-0 justify-center">
                  {state === "failed" ? (
                    <TriangleAlert {...SMALL} size={16} className="text-[var(--destructive)]" />
                  ) : state === "done" ? (
                    <Check {...SMALL} size={16} className="text-[var(--toolbar-icon)]" />
                  ) : !current ? (
                    <Circle {...SMALL} className="text-[var(--panel-muted-fg)]" />
                  ) : row.chip === "You" && !run.measuring ? (
                    <span aria-hidden className="size-2 rounded-full bg-[var(--editor-accent)]" />
                  ) : (
                    <LoaderCircle {...SMALL} size={16} className="text-[var(--toolbar-icon)] motion-safe:animate-spin" />
                  )}
                </span>
                <span className={state === "failed" ? "text-[var(--destructive)]" : ""}>{row.label}</span>
                <span className="grow" />
                <span aria-label={CHIP_NAME[row.chip]} className="rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] px-1.5 text-[11px] text-[var(--panel-muted-fg)]">
                  {row.chip}
                </span>
                <span className="sr-only">{state}</span>
              </div>
              {state === "failed" && run.failure !== null ? <span className="pl-7 text-xs text-[var(--destructive)]">{run.failure}</span> : null}
              {current && row.button !== null ? (
                <div className="pl-7">
                  <RowButton row={row} failure={run.failure} measuring={run.measuring} cause={cause} />
                </div>
              ) : null}
            </li>
          );
        })}
      </ol>
    </section>
  );
}
