import { Check, Gauge, Square, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH } from "@/components/ui/looks";
import type { SmartSimplifyApi } from "@/hooks/useSmartSimplify";
import { SMART_AMOUNT_FIELD, SMART_ANGLE_FIELD, smartAmountMax, smartNodesField, smartReadoutParts, smartTooltipNote } from "@/lib/nodeEditText";

/**
 * The Smart simplify bar (`0172` UX notes 6, like the Simplify bar): it replaces the Node or Select
 * bar while open. Amount and, with one path, Nodes (the two always agree), the Keep corners toggle
 * with its Angle, the readout, and at the far right Cancel and Apply; Enter or Ctrl+Enter applies,
 * Escape cancels. The preview itself is the session's.
 */
export function SmartSimplifyBar({ api, onApplied, onReturnFocus }: { api: SmartSimplifyApi; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
  const { view } = api;
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });
  const barRef = useRef<HTMLDivElement>(null);
  // Opening puts the focus on the Amount field (UX notes 6.1).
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
  const nothing = view.nodesAfter === view.nodesBefore;
  const blocked = view.working || view.tooFew || nothing;
  const apply = () => {
    if (blocked) return;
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
  const readout = smartReadoutParts(view).join(", ");
  const amountMax = smartAmountMax(view.nodesBefore, view.reachableNodes);
  const nodesField = smartNodesField(view.nodesBefore, Math.max(view.floorNodes, view.reachableNodes));
  return (
    <div
      ref={barRef}
      data-context-bar=""
      data-smart-simplify-bar=""
      role="toolbar"
      aria-label="Smart simplify"
      className="pointer-events-auto flex min-w-0 max-w-full flex-wrap items-center gap-x-2 rounded-[8px] px-2 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      onKeyDown={onKeyDown}
    >
      <div {...(view.tooFew ? { inert: true, "aria-disabled": true } : {})} className={view.tooFew ? "opacity-40" : undefined}>
        <CentreField field={{ ...SMART_AMOUNT_FIELD, max: amountMax > 0 ? amountMax : SMART_AMOUNT_FIELD.max, typedMax: amountMax > 0 ? amountMax : SMART_AMOUNT_FIELD.max }} value={Math.min(view.amountPercent, amountMax > 0 ? amountMax : 100)} onValue={api.setAmount} onReturnFocus={onReturnFocus} />
      </div>
      {view.singlePath && !view.tooFew ? <CentreField field={nodesField} value={view.nodesAfter} onValue={api.setNodes} onReturnFocus={onReturnFocus} /> : null}
      <Tooltip side="bottom" content="Keep corners">
        <button
          type="button"
          aria-label="Keep corners"
          aria-pressed={view.keepCorners}
          onClick={() => api.setCorners(!view.keepCorners, view.cornerDegrees)}
          className="flex size-7 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring aria-pressed:bg-[var(--editor-accent-hover)]"
        >
          <Square {...GLYPH} aria-hidden />
        </button>
      </Tooltip>
      {view.keepCorners ? <CentreField field={{ ...SMART_ANGLE_FIELD }} value={view.cornerDegrees} onValue={(degrees) => api.setCorners(true, degrees)} onReturnFocus={onReturnFocus} /> : null}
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
          <Button variant="primary" size="bar" icon={Check} aria-disabled={blocked || undefined} onClick={apply}>
            Apply
          </Button>
        </Tooltip>
      </div>
    </div>
  );
}

/** The Smart simplify button of the Reduce group (`0172` UX notes 4): `Gauge`, dimmed with its
 * reason and still a Tab stop when no path is selected. */
export function SmartSimplifyButton({ enabled, onPress, size = "size-7" }: { enabled: boolean; onPress: () => void; size?: string }) {
  const buttonClassName = `flex ${size} items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-ring aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`;
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">Smart simplify…</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{smartTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label="Smart simplify"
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
        <Gauge {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}
