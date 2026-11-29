// The Handwriting mode's controls (`specs/0158-pen-display` slice 6 criterion 1; UX notes 15.2):
// the Text mode choice of the main Text bar, the Pause field, the Convert button and the
// "Experimental" state label, in the main bar (28 px) and the pen strip (48 px).
import { Signature, Type } from "lucide-react";
import { GLYPH } from "@/components/ui/looks";

import { TraceField } from "@/components/TraceField";
import { Button } from "@/components/ui/button";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import { MODE_TOOLTIP, NOTHING_WRITTEN, PAUSE_PARAM, PAUSE_TOOLTIP, pauseDisplay } from "@/lib/handwriting";

type TextModeCode = "type" | "handwriting";

/** The Text tool's mode, the first group of the Text bar: Type (today's tool) or Handwriting. */
export function TextModeGroup({ handwriting, onChange, onReturnFocus }: {
  handwriting: boolean;
  onChange: (handwriting: boolean) => void;
  onReturnFocus: () => void;
}) {
  return (
    <ToggleGroup<TextModeCode>
      label="Text mode"
      description="Handwriting is experimental"
      options={[
        { value: "type", label: "Type", tooltip: "Type: click to place a text and type", icon: <span className="flex items-center gap-1 px-2"><Type {...GLYPH} aria-hidden />Type</span>, width: 64 },
        {
          value: "handwriting",
          label: "Handwriting",
          tooltip: MODE_TOOLTIP,
          icon: <span className="flex items-center gap-1 px-2"><Signature {...GLYPH} aria-hidden />Handwriting</span>,
          width: 112,
        },
      ]}
      value={handwriting ? "handwriting" : "type"}
      onChange={(code) => onChange(code === "handwriting")}
      itemWidth={64}
      bar
      tooltipSide="bottom"
      onReturnFocus={onReturnFocus}
    />
  );
}

/** Pause and Convert with the "Experimental" label; `tall` for the pen strip's 48 px. */
export function HandwritingActions({ pause, hasInk, tall = false, pen = false, onPause, onConvert, onReturnFocus }: {
  pause: number;
  hasInk: boolean;
  tall?: boolean;
  pen?: boolean;
  onPause: (seconds: number) => void;
  onConvert: () => void;
  onReturnFocus: () => void;
}) {
  return (
    <div className="flex items-center gap-1">
      <Tooltip side="bottom" content={PAUSE_TOOLTIP}>
        <div>
          <TraceField
            param={PAUSE_PARAM}
            name="Handwriting pause"
            width={tall ? 130 : 112}
            tall={tall}
            value={pause}
            display={pauseDisplay(pause)}
            onValue={onPause}
            onEndDrag={() => undefined}
            onCreate={() => undefined}
            onReturnFocus={onReturnFocus}
          />
        </div>
      </Tooltip>
      <Button
        variant="primary"
        size="bar"
        icon={Signature}
        data-handwriting-convert=""
        aria-label="Convert handwriting"
        aria-disabled={hasInk ? undefined : true}
        tooltip={
          <span>
            <span className="block">{pen ? "Convert" : "Convert (Enter)"}</span>
            {hasInk ? null : <span className="block">{NOTHING_WRITTEN}</span>}
          </span>
        }
        className={tall ? "my-1 h-12 min-w-[104px]" : "my-1 min-w-[72px]"}
        onClick={() => {
          if (hasInk) onConvert();
          onReturnFocus();
        }}
      >
        Convert
      </Button>
      <span aria-hidden className="ml-2 text-xs text-[var(--toolbar-icon)] opacity-70">
        Experimental
      </span>
    </div>
  );
}
