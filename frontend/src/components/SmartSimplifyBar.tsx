import { Check, Gauge, Square, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { Button } from "@/components/ui/button";
import type { BarLength } from "@/lib/barLength";
import { useApplyBarKey } from "@/hooks/useApplyBarKey";
import { useDebouncedStatus } from "@/hooks/useDebouncedStatus";
import { OperationReadout } from "@/components/SimplifyBar";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, glyphButtonClass } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { SmartSimplifyApi } from "@/hooks/useSmartSimplify";
import { SMART_BUTTON_NAME, SMART_AMOUNT_FIELD, SMART_ANGLE_FIELD, smartAmountMax, smartNodesField, smartReadoutParts, smartTooltipNote } from "@/lib/nodeEditText";

/** The Corner angle field: 96 px (UX notes 6.3). */
const ANGLE_FIELD_WIDTH = 96;

/**
 * The Smart simplify bar (`0172` UX notes 6, like the Simplify bar): it replaces the Node or Select
 * bar while open. Amount and, with one path, Nodes (the two always agree), the Keep corners toggle
 * with its Angle, the readout, and at the far right Cancel and Apply; Enter or Ctrl+Enter applies,
 * Escape cancels. The preview itself is the session's.
 */
export function SmartSimplifyBar({ api, barLength, onApplied, onReturnFocus }: { api: SmartSimplifyApi; barLength: BarLength; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
  const { view } = api;
  const latest = useRef(api);
  useEffect(() => {
    latest.current = api;
  });
  const barRef = useRef<HTMLDivElement>(null);
  // Opening puts the focus on the Amount field (UX notes 6.1).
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
  const nothing = view.nodesAfter === view.nodesBefore;
  const blocked = view.working || view.tooFew || nothing;
  const apply = () => {
    if (blocked) return;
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
    }
  };
  const parts = smartReadoutParts(view, barLength);
  const readout = useDebouncedStatus(view.working ? "" : parts.join(", "));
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
      {/* The bar look with its label (UX notes 6.3), the one Pressed look of every toggle. */}
      <ToggleButton
        icon={Square}
        look="bar"
        label="Keep corners"
        pressed={view.keepCorners}
        onPressedChange={(pressed) => api.setCorners(pressed, view.cornerDegrees)}
        onReturnFocus={onReturnFocus}
      />
      {view.keepCorners ? <CentreField field={{ ...SMART_ANGLE_FIELD }} value={view.cornerDegrees} onValue={(degrees) => api.setCorners(true, degrees)} onReturnFocus={onReturnFocus} width={ANGLE_FIELD_WIDTH} /> : null}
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
  const buttonClassName = glyphButtonClass(size);
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">{SMART_BUTTON_NAME}</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{smartTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label={SMART_BUTTON_NAME}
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
