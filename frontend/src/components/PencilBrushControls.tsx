// The Pencil's brush controls the Pencil bar and the pen strip share (`specs/0158-pen-display`
// slice 4 criteria 1, 15, 23, 30; UX notes 13.2, design-system row "Pencil brush controls"):
// Brush, Profile, Nib angle and Blob, at the bar's 28px or the pen strip's 48px; slice 5's Shape mode
// and Hold (UX notes 14.1).
import { Blend, Shapes } from "lucide-react";

import { TraceField } from "@/components/TraceField";
import { ToggleButton } from "@/components/ui/toggle-button";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import {
  BLOB_TOOLTIP,
  BRUSHES,
  HOLD_PARAM,
  HOLD_TOOLTIP,
  NIB_ANGLE_PARAM,
  NIB_ANGLE_TOOLTIP,
  PEN_BRUSH_WIDTHS,
  PROFILES,
  SHAPE_MODE_TOOLTIP,
} from "@/lib/pencilBar";
import { type PencilSettingsState, pencilSettings, setPencilSettings } from "@/lib/pencilSettings";

interface ControlProps {
  settings: PencilSettingsState;
  /** The pen strip's 48px targets instead of the bar's 28px. */
  tall?: boolean;
  onReturnFocus: () => void;
}

/** Brush: Round | Calligraphy | Marker, a text radio group. */
export function BrushChoice({ settings, tall = false, onReturnFocus }: ControlProps) {
  const options = BRUSHES.map((brush) => ({ ...brush, width: tall ? PEN_BRUSH_WIDTHS[brush.value] : brush.width }));
  return (
    <ToggleGroup
      label="Brush"
      options={options}
      value={settings.brush}
      onChange={(brush) => setPencilSettings({ ...pencilSettings(), brush })}
      itemWidth={tall ? 80 : 64}
      itemHeight={tall ? 48 : 28}
      bar
      tooltipSide="bottom"
      onReturnFocus={onReturnFocus}
    />
  );
}

/** Profile: Pressure and the Style panel's four presets, icon items (Round only). */
export function ProfileChoice({ settings, tall = false, onReturnFocus }: ControlProps) {
  const size = tall ? 20 : 16;
  const options = PROFILES.map((profile) => ({
    value: profile.value,
    label: profile.label,
    tooltip: profile.tooltip,
    icon: (
      <svg aria-hidden viewBox="0 0 24 24" width={size} height={size}>
        <path d={profile.glyph} fill="currentColor" />
      </svg>
    ),
  }));
  return (
    <ToggleGroup
      label="Width profile"
      options={options}
      value={settings.profile}
      onChange={(profile) => setPencilSettings({ ...pencilSettings(), profile })}
      itemWidth={tall ? 48 : 32}
      itemHeight={tall ? 48 : 28}
      bar
      tooltipSide="bottom"
      onReturnFocus={onReturnFocus}
    />
  );
}

/** Nib angle: whole degrees 0 to 179 (Calligraphy only). */
export function NibAngleField({ settings, tall = false, onReturnFocus }: ControlProps) {
  return (
    <Tooltip side="bottom" content={NIB_ANGLE_TOOLTIP}>
      <div>
        <TraceField
          param={NIB_ANGLE_PARAM}
          name="Nib angle"
          width={tall ? 130 : 112}
          tall={tall}
          value={settings.nibAngle}
          onValue={(value) =>
            setPencilSettings({ ...pencilSettings(), nibAngle: Math.round(Math.min(179, Math.max(0, value))) })
          }
          onEndDrag={() => undefined}
          onCreate={() => undefined}
          onReturnFocus={onReturnFocus}
        />
      </div>
    </Tooltip>
  );
}

/** Blob: an outline stroke merges with shapes of its fill (Calligraphy and Marker only). */
export function BlobToggle({ settings, tall = false, onReturnFocus }: ControlProps) {
  return (
    <ToggleButton
      icon={Blend}
      look="bar"
      label="Blob"
      tooltip={BLOB_TOOLTIP}
      pressed={settings.blob}
      onPressedChange={(on) => setPencilSettings({ ...pencilSettings(), blob: on })}
      onReturnFocus={onReturnFocus}
      className={tall ? "h-12! pointer-coarse:h-12!" : undefined}
    />
  );
}

/** Shape mode: a sure stroke becomes a shape, a scribble deletes (main window, Round only). */
export function ShapeModeToggle({ settings, onReturnFocus }: ControlProps) {
  return (
    <ToggleButton
      icon={Shapes}
      look="bar"
      label="Shape mode"
      tooltip={SHAPE_MODE_TOOLTIP}
      pressed={settings.shapeMode}
      onPressedChange={(on) => setPencilSettings({ ...pencilSettings(), shapeMode: on })}
      onReturnFocus={onReturnFocus}
    />
  );
}

/** Hold: seconds of stillness at a stroke's end that turn it into a shape, 0 off. */
export function HoldField({ settings, tall = false, onReturnFocus }: ControlProps) {
  return (
    <Tooltip side="bottom" content={HOLD_TOOLTIP}>
      <div>
        <TraceField
          param={HOLD_PARAM}
          name="Hold time"
          width={tall ? 130 : 112}
          tall={tall}
          value={settings.hold}
          onValue={(value) =>
            setPencilSettings({ ...pencilSettings(), hold: Math.round(Math.min(2, Math.max(0, value)) * 10) / 10 })
          }
          onEndDrag={() => undefined}
          onCreate={() => undefined}
          onReturnFocus={onReturnFocus}
        />
      </div>
    </Tooltip>
  );
}
