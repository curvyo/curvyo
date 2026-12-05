import { BrushCleaning, Check, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { Button } from "@/components/ui/button";
import { OperationReadout } from "@/components/SimplifyBar";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH } from "@/components/ui/looks";
import type { SmallPathsApi } from "@/hooks/useSmallPaths";
import { SMALL_PATHS_FIELD, lockedOrHiddenReadout, smallPathsReadout, smallPathsTooltipNote } from "@/lib/nodeEditText";

/** The "Smaller than" field: wide enough that the label and "1000.000 mm" never overlap (UX
 * review). */
const SMALLER_THAN_FIELD_WIDTH = 196;

/**
 * The Remove small paths bar (`0172` UX notes 6, like the Simplify bar): it replaces the Node or
 * Select bar while open. The "Smaller than" field, the readout "Removes 14 of 212 paths", and at
 * the far right Cancel and Apply; Enter or Ctrl+Enter applies, Escape cancels. The preview itself
 * is the session's.
 */
export function RemoveSmallPathsBar({ api, onApplied, onReturnFocus }: { api: SmallPathsApi; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
  const { view } = api;
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });
  const barRef = useRef<HTMLDivElement>(null);
  // Opening puts the focus on the field (UX notes 6.1).
  useEffect(() => {
    barRef.current?.querySelector<HTMLElement>("[role=spinbutton]")?.focus();
  }, []);
  // Escape with the focus anywhere else cancels too.
  useEffect(() => {
    const onWindowKey = (event: globalThis.KeyboardEvent) => {
      const target = event.target;
      const entry = target instanceof HTMLElement && (target.tagName === "INPUT" || target.tagName === "TEXTAREA");
      if (event.key !== "Escape" || (entry && event.defaultPrevented)) return;
      event.preventDefault();
      latest.current.cancel();
      onReturnFocus();
    };
    window.addEventListener("keydown", onWindowKey);
    return () => window.removeEventListener("keydown", onWindowKey);
  }, [onReturnFocus]);
  // Nothing under the limit: Apply is dimmed, its tooltip says why (UX notes 6.4).
  const nothing = view.removed === 0;
  const apply = () => {
    if (nothing) return;
    onApplied(api.apply());
    onReturnFocus();
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      api.cancel();
      onReturnFocus();
    } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      event.stopPropagation();
      apply();
    }
  };
  const parts = [smallPathsReadout(view.removed, view.total, view.thresholdMm), lockedOrHiddenReadout(view.lockedOrHidden)].filter((part) => part !== null);
  const readout = parts.join(", ");
  return (
    <div
      ref={barRef}
      data-context-bar=""
      data-remove-small-bar=""
      role="toolbar"
      aria-label="Remove small paths"
      className="pointer-events-auto flex min-w-0 max-w-full flex-wrap items-center gap-x-2 rounded-[8px] px-2 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      onKeyDown={onKeyDown}
    >
      <CentreField field={{ ...SMALL_PATHS_FIELD }} value={view.thresholdMm} onValue={api.setThreshold} onReturnFocus={onReturnFocus} width={SMALLER_THAN_FIELD_WIDTH} />
      <OperationReadout parts={parts} />
      <p role="status" className="sr-only">
        {readout}
      </p>
      <div className="ml-auto flex h-9 items-center gap-1">
        <Button
          size="bar"
          icon={X}
          onClick={() => {
            api.cancel();
            onReturnFocus();
          }}
        >
          Cancel
        </Button>
        <Tooltip
          side="bottom"
          content={
            <div className="max-w-[260px]">
              <div>Apply (Enter)</div>
              {nothing ? <div style={{ color: "var(--panel-muted-fg)" }}>{parts[0]}</div> : null}
            </div>
          }
        >
          <Button variant="primary" size="bar" icon={Check} aria-disabled={nothing || undefined} onClick={apply}>
            Apply
          </Button>
        </Tooltip>
      </div>
    </div>
  );
}

/** The Remove small paths button of the Reduce group (`0172` UX notes 4): `BrushCleaning`, dimmed
 * with its reason and still a Tab stop while nothing is selected. */
export function RemoveSmallPathsButton({ enabled, onPress, size = "size-7" }: { enabled: boolean; onPress: () => void; size?: string }) {
  const buttonClassName = `flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`;
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">Remove small paths…</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{smallPathsTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label="Remove small paths"
        aria-disabled={!enabled}
        onClick={(event) => {
          if (!enabled) {
            event.preventDefault();
            return;
          }
          onPress();
        }}
        className={buttonClassName}
      >
        <BrushCleaning {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}
