import { ChevronDown, ChevronRight } from "lucide-react";
import { useContext, useId, useState } from "react";

import { SMALL_GLYPH } from "@/components/ui/looks";
import { HistoryFolds } from "@/lib/historyFolds";
import { historyRowKey } from "@/lib/machinesTabMemory";
import { type UnitTask, historyLine } from "@/lib/serviceState";

/** The folded History of a task (`specs/zxzg-machine-maintenance` criterion 23, UX notes 14):
 * nothing without an entry; read-only lines, newest first, under the chevron row. */
export function ServiceHistory({ machineId, task }: { machineId: string; task: UnitTask }) {
  const folds = useContext(HistoryFolds);
  const [ownOpen, setOwnOpen] = useState(false);
  const [thisYear] = useState(() => new Date().getFullYear());
  const listId = useId();
  if (task.history.length === 0) return null;
  const key = historyRowKey(machineId, task.task_id);
  const open = folds ? folds.open.has(key) : ownOpen;
  const toggle = () => (folds ? folds.toggle(key, !open) : setOwnOpen(!open));
  return (
    <div className="flex flex-col">
      <button
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={`History of ${task.name}`}
        className="flex h-5 w-[228px] items-center gap-1 rounded-[5px] text-xs text-[var(--panel-muted-fg)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
        onClick={toggle}
      >
        {open ? <ChevronDown {...SMALL_GLYPH} aria-hidden /> : <ChevronRight {...SMALL_GLYPH} aria-hidden />}
        History
      </button>
      {open ? (
        <ul id={listId} className="flex flex-col gap-0.5 pl-4 text-xs leading-4 tabular-nums text-[var(--panel-muted-fg)]">
          {task.history.map((entry, index) => {
            const line = historyLine(entry, task.unit, thisYear);
            return (
              <li key={`${entry.at}:${index}`} className="w-[212px] truncate">
                {line}
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
