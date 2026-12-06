import { Check, TriangleAlert, Waypoints, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_STROKE, glyphButtonClass } from "@/components/ui/looks";
import type { BarLength } from "@/lib/barLength";
import { useApplyBarKey } from "@/hooks/useApplyBarKey";
import { useDebouncedStatus } from "@/hooks/useDebouncedStatus";
import type { SimplifyApi } from "@/hooks/useSimplify";
import { SIMPLIFY_BUTTON_NAME, SIMPLIFY_FIELD, deviationReadout, nodesReadout, readoutIsWarning, simplifyTooltipNote, unchangedReasonReadouts } from "@/lib/nodeEditText";

/** The Tolerance field: wide enough that "Tolerance" and "10.000 mm" never overlap (UX review). */
const TOLERANCE_FIELD_WIDTH = 168;

/**
 * The readout of an operation bar (`0172` UX notes 6.1): 12 px `--toolbar-icon`, tabular figures,
 * items 12 px apart on one line, at least 240 px wide so the buttons after it do not jitter.
 */
export function OperationReadout({ parts }: { parts: readonly string[] }) {
  return (
    <span className="flex min-h-9 max-w-full min-w-[240px] flex-wrap items-center gap-x-3 text-xs text-[var(--toolbar-icon)] tabular-nums" aria-hidden>
      {parts.map((part) => (
        <span key={part} className="inline-flex items-center gap-1 whitespace-nowrap">
          {readoutIsWarning(part) ? <TriangleAlert size={12} strokeWidth={ICON_STROKE} absoluteStrokeWidth aria-hidden /> : null}
          {part}
        </span>
      ))}
    </span>
  );
}

/**
 * The Simplify bar (`0172` UX notes 6; the app has no popups): it replaces the Node or Select bar
 * while open. The Tolerance field, the readout, and at the far right Cancel and Apply; Enter or
 * Ctrl+Enter applies, Escape cancels. The preview itself is the session's.
 */
export function SimplifyBar({ api, barLength, onApplied, onReturnFocus }: { api: SimplifyApi; barLength: BarLength; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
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
  const apply = () => {
    if (view.working) return;
    onApplied(api.apply());
    onReturnFocus();
  };
  useApplyBarKey(apply);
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
    } else if (event.key.toLowerCase() === "l" && (event.ctrlKey || event.metaKey) && !event.shiftKey && !event.altKey) {
      // Ctrl+L in the open bar applies, so Ctrl+L, Ctrl+L simplifies at the remembered tolerance
      // (UX notes 6.1); never the browser's address bar. Ignored while a number is being typed.
      event.preventDefault();
      event.stopPropagation();
      const typing = event.target instanceof HTMLInputElement;
      if (!typing && !event.repeat) apply();
    }
  };
  const parts = view.working ? ["Working…"] : [nodesReadout(view.nodesBefore, view.nodesAfter), deviationReadout(view.maxDeviationMm, barLength), ...unchangedReasonReadouts({ unchanged: view.unchanged, area: view.unchangedArea, crossing: view.unchangedCrossing, nothingChanged: view.nodesAfter === view.nodesBefore })];
  const readout = useDebouncedStatus(view.working ? "" : parts.join(", "));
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
      <CentreField field={{ ...SIMPLIFY_FIELD }} value={view.toleranceMm} barLength={barLength} onValue={api.setTolerance} onReturnFocus={onReturnFocus} width={TOLERANCE_FIELD_WIDTH} />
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
  const buttonClassName = glyphButtonClass(size);
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">{SIMPLIFY_BUTTON_NAME}</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{simplifyTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label={SIMPLIFY_BUTTON_NAME}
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
