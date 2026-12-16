import { ChevronDown, ChevronRight, ClipboardPaste, Columns2, Copy, RotateCcw } from "lucide-react";
import { useId } from "react";

import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { AdjustmentsApi } from "@/hooks/useAdjustments";
import type { AdjustmentsView } from "@/lib/adjustmentsView";

export const HEADER_BUTTON =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)] aria-disabled:cursor-default aria-disabled:opacity-40 aria-disabled:hover:bg-transparent";

interface HeaderProps {
  view: AdjustmentsView;
  adjust: AdjustmentsApi;
  onToggleBeforeAfter: () => void;
  /** Whether Advanced is open (criterion 42). */
  advanced: boolean;
  /** The ids of the two regions the disclosure opens. */
  controls: string;
  /** The changed marker's description while folded, `null` for no dot (criterion 43). */
  changed: string | null;
  onToggleAdvanced: () => void;
}

/**
 * The header of the picture block (`specs/cb8k-image-sharpen` criterion 42, `ux-notes.md` §9.2;
 * `specs/0135` §3.1): the Advanced disclosure in the left slot, then Before and after, Copy and
 * Paste adjustments, Restore original. Paste and Restore are greyed, never hidden.
 */
export function AdjustmentsHeader({ view, adjust, onToggleBeforeAfter, advanced, controls, changed, onToggleAdvanced }: HeaderProps) {
  const changedId = useId();
  const Chevron = advanced ? ChevronDown : ChevronRight;
  return (
    <div className="flex h-7 items-center justify-between">
      {/* No tooltip: the word names it. The button never moves; a press keeps the focus on it. */}
      <button
        type="button"
        data-advanced=""
        aria-expanded={advanced}
        aria-controls={controls}
        aria-describedby={changed === null ? undefined : changedId}
        onClick={onToggleAdvanced}
        className="flex h-7 shrink-0 items-center gap-1 rounded-[5px] px-1 text-xs font-semibold text-[var(--panel-muted-fg)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
      >
        <Chevron {...SMALL_GLYPH} aria-hidden className="shrink-0" />
        Advanced
        {changed === null ? null : (
          <>
            <span
              aria-hidden
              data-changed-marker=""
              className="size-1.5 shrink-0 rounded-full bg-[var(--editor-accent)] ring-1 ring-[var(--panel-bg)]"
            />
            <span id={changedId} className="sr-only">
              {changed}
            </span>
          </>
        )}
      </button>
      <div className="flex gap-1">
        <Tooltip side="top" content="Before and after">
          <button
            type="button"
            aria-label="Before and after"
            aria-pressed={view.beforeAfterOpen}
            onClick={onToggleBeforeAfter}
            className={HEADER_BUTTON}
          >
            <Columns2 {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        <Tooltip side="top" content="Copy adjustments">
          <button type="button" aria-label="Copy adjustments" onClick={() => void adjust.copyAdjustments()} className={HEADER_BUTTON}>
            <Copy {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        <Tooltip side="top" content="Paste adjustments">
          <button
            type="button"
            aria-label="Paste adjustments"
            aria-disabled={!view.pasteEnabled}
            onClick={() => {
              if (view.pasteEnabled) adjust.pasteAdjustments();
            }}
            className={HEADER_BUTTON}
          >
            <ClipboardPaste {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        <Tooltip side="top" content="Restore original">
          <button
            type="button"
            aria-label="Restore original"
            aria-disabled={!view.restoreEnabled}
            onClick={() => {
              if (view.restoreEnabled) adjust.restoreOriginal();
            }}
            className={HEADER_BUTTON}
          >
            <RotateCcw {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
    </div>
  );
}
