import { LoaderCircle, RotateCcw, X } from "lucide-react";
import { type MouseEvent } from "react";

import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { continueAction, continueActionName, continueQuestion } from "@/lib/continueJob";
import { ignoredKey } from "@/lib/sendArm";
import { type ListEntry } from "@/lib/jobList";

const ACTION =
  "flex h-7 min-w-[160px] shrink-0 items-center justify-center gap-1 rounded-[5px] border border-[var(--armed-accent)] bg-white px-3 text-xs text-[var(--armed-accent)] outline-none hover:bg-[var(--armed-accent)] hover:text-white focus-visible:bg-[var(--armed-accent)] focus-visible:text-white focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 active:bg-[var(--armed-accent)] active:text-white aria-disabled:cursor-default aria-disabled:opacity-40 aria-disabled:hover:bg-white aria-disabled:hover:text-[var(--armed-accent)] pointer-coarse:h-9";

/** The Start group of the Continue bar (`specs/x0k2-continue-job` ux-notes 7): the question, Cancel and the
 * action, greyed with its cause. The safety checklist hides the question and the action. */
export function StartGroup({
  row,
  line,
  checklistDue,
  cause,
  sending,
  onCancel,
  onSend,
}: {
  row: ListEntry;
  line: number;
  checklistDue: boolean;
  /** Why the action waits, `null` when it presses. */
  cause: string | null;
  sending: boolean;
  onCancel: () => void;
  onSend: (event: MouseEvent<HTMLButtonElement>) => void;
}) {
  return (
    <div role="group" aria-label="Start" className="flex flex-wrap items-center gap-2">
      {checklistDue ? null : <span className="text-xs text-[var(--toolbar-icon)]">{continueQuestion(row, line)}</span>}
      <Button icon={X} size="bar" className="min-w-[76px]" data-cancel onClick={onCancel}>
        Cancel
      </Button>
      {checklistDue ? null : (
        <Tooltip side="bottom" content={cause === null ? continueAction(line) : `${continueAction(line)}\n${cause}`}>
          <button
            type="button"
            aria-label={continueActionName(row, line)}
            aria-disabled={cause !== null || sending || undefined}
            aria-busy={sending || undefined}
            aria-description={cause ?? undefined}
            className={ACTION}
            onKeyDown={(event) => {
              if (ignoredKey(event.key, event.repeat)) event.preventDefault();
            }}
            onClick={onSend}
          >
            {sending ? <LoaderCircle {...GLYPH} aria-hidden className="motion-safe:animate-spin" /> : <RotateCcw {...GLYPH} aria-hidden />}
            {continueAction(line)}
          </button>
        </Tooltip>
      )}
    </div>
  );
}
