import { Check, Octagon, SquareRoundCorner, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef } from "react";

import { CentreField } from "@/components/CentreLinesButton";
import { OperationReadout } from "@/components/SimplifyBar";
import { Button } from "@/components/ui/button";
import { GLYPH, glyphButtonClass } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { useApplyBarKey } from "@/hooks/useApplyBarKey";
import { useDebouncedStatus } from "@/hooks/useDebouncedStatus";
import type { RoundCornersApi } from "@/hooks/useRoundCorners";
import type { BarLength } from "@/lib/barLength";
import { ROUND_CORNERS_BUTTON_NAME, cornerRoundField, cornerRoundReadoutParts, roundCornersTooltipNote } from "@/lib/nodeEditText";

/** The Radius field: wide enough for "Distance" and "1000.00 mm" (UX 20). */
const RADIUS_FIELD_WIDTH = 170;

/**
 * The Round corners bar (`0172` UX notes 20, like the Simplify bar): it replaces the Node bar while
 * open. The Radius field (Distance with Chamfer), the Chamfer toggle, the readout, and at the far
 * right Cancel and Apply; Enter or Ctrl+Enter applies, Escape cancels. The preview is the session's.
 */
export function RoundCornersBar({ api, barLength, onApplied, onReturnFocus }: { api: RoundCornersApi; barLength: BarLength; onApplied: (notice: string | null) => void; onReturnFocus: () => void }) {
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
  const parts = cornerRoundReadoutParts(view, view.chamfer, barLength);
  const nothing = view.rounded === 0;
  const readout = useDebouncedStatus(parts.join(", "));
  const apply = () => {
    if (nothing) return;
    onApplied(api.apply(barLength));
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
  return (
    <div
      ref={barRef}
      data-context-bar=""
      data-round-corners-bar=""
      role="toolbar"
      aria-label="Round corners"
      className="pointer-events-auto flex min-w-0 max-w-full flex-wrap items-center gap-x-2 rounded-[8px] px-2 text-sm"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      onKeyDown={onKeyDown}
    >
      <CentreField field={{ ...cornerRoundField(view.chamfer) }} value={view.amountMm} barLength={barLength} onValue={api.setAmount} onReturnFocus={onReturnFocus} width={RADIUS_FIELD_WIDTH} />
      <ToggleButton icon={Octagon} look="bar" label="Chamfer" pressed={view.chamfer} onPressedChange={api.setChamfer} onReturnFocus={onReturnFocus} />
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

/** The Round corners opener of the Nodes group (`0172` UX 20): `SquareRoundCorner`, dimmed with its
 * reason and still a Tab stop while no corner node is selected. */
export function RoundCornersButton({ enabled, onPress, size = "size-7" }: { enabled: boolean; onPress: () => void; size?: string }) {
  return (
    <Tooltip
      side="bottom"
      content={
        <div className="max-w-[260px]">
          <div className="font-semibold whitespace-nowrap">{ROUND_CORNERS_BUTTON_NAME}</div>
          <div style={{ color: "var(--panel-muted-fg)" }}>{roundCornersTooltipNote(enabled)}</div>
        </div>
      }
    >
      <button
        type="button"
        aria-label={ROUND_CORNERS_BUTTON_NAME}
        aria-disabled={!enabled}
        onClick={(event) => {
          if (!enabled) {
            event.preventDefault();
            return;
          }
          onPress();
        }}
        className={glyphButtonClass(size)}
      >
        <SquareRoundCorner {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}
