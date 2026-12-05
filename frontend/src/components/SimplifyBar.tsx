import { Check, Waypoints, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH } from "@/components/ui/looks";
import type { SimplifyApi } from "@/hooks/useSimplify";
import { SIMPLIFY_FIELD, deviationReadout, nodesReadout, simplifyTooltipNote, unchangedReadout } from "@/lib/nodeEditText";

/**
 * The Simplify bar (`0172` UX notes 6; the app has no popups): it replaces the Node or Select bar
 * while open. The Tolerance field, the readout, and at the far right Cancel and Apply; Enter or
 * Ctrl+Enter applies, Escape cancels. The preview itself is the session's.
 */
export function SimplifyBar({ api, onApplied, onReturnFocus }: { api: SimplifyApi; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
  const { view } = api;
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });
  const barRef = useRef<HTMLDivElement>(null);
  // Opening puts the focus on the field (UX notes 6.1).
  useEffect(() => {
    barRef.current?.querySelector<HTMLElement>("[role=slider]")?.focus();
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
  const apply = () => {
    if (view.working) return;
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
  const unchanged = unchangedReadout(view.unchanged);
  const readout = view.working ? "Working…" : [nodesReadout(view.nodesBefore, view.nodesAfter), deviationReadout(view.maxDeviationMm), unchanged].filter((part) => part !== null).join(", ");
  return (
    <div
      ref={barRef}
      data-context-bar=""
      data-simplify-bar=""
      role="toolbar"
      aria-label="Simplify"
      className="pointer-events-auto flex min-w-0 max-w-full flex-wrap items-center gap-x-2 rounded-[8px] px-2 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      onKeyDown={onKeyDown}
    >
      <CentreField field={{ ...SIMPLIFY_FIELD }} value={view.toleranceMm} onValue={api.setTolerance} onReturnFocus={onReturnFocus} />
      <span className="flex h-9 items-center text-xs tabular-nums" aria-hidden>
        {readout}
      </span>
      <p role="status" className="sr-only">
        {view.working ? "" : readout}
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
        <Tooltip side="bottom" content="Apply (Enter)">
          <Button variant="primary" size="bar" icon={Check} aria-disabled={view.working || undefined} onClick={apply}>
            Apply
          </Button>
        </Tooltip>
      </div>
    </div>
  );
}

/** The Simplify button of the Reduce group (`0172` UX notes 4): `Waypoints`, dimmed with its reason
 * and still a Tab stop when no path is selected. */
export function SimplifyButton({ enabled, onPress, size = "size-7" }: { enabled: boolean; onPress: () => void; size?: string }) {
  const buttonClassName = `flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`;
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">Simplify…</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{simplifyTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label="Simplify"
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
        <Waypoints {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}
