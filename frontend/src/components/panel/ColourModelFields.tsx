import { FileInput, X } from "lucide-react";

import { ControlButton } from "@/components/panel/PaletteControlButton";
import { ValueField } from "@/components/panel/ValueField";
import { Tooltip } from "@/components/ui/tooltip";
import { ToggleGroup } from "@/components/ui/toggle-group";
import type { ColourBlocksApi } from "@/hooks/useColourBlocks";
import type { ColourSide } from "@/lib/colourBlocksView";
import {
  FIELD_MESSAGES,
  MODEL_LABELS,
  MODEL_NAMES,
  type ColourModelName,
  dragValue,
  profileLine,
  profileTip,
  shownValue,
  stepSize,
  unitWords,
  valueWords,
} from "@/lib/colourModels";
import { HELP_SETTINGS_FIELD } from "@/lib/sliderNames";

// No reset on a colour channel (conflict c83), so the help line names none; Cmd on a Mac as ValueField's.
const HELP = HELP_SETTINGS_FIELD.replaceAll("Ctrl", /Mac|iPhone|iPad/.test(navigator.platform) ? "Cmd" : "Ctrl");

const OPTIONS = MODEL_NAMES.map((model) => ({
  value: model,
  label: MODEL_LABELS[model],
  tooltip: "",
  icon: null,
  text: MODEL_LABELS[model],
  // 61, 60, 60, 60 including the border (UX notes U29).
  width: model === "rgb" ? 61 : 60,
}));

interface ColourModelFieldsProps {
  side: ColourSide;
  /** "Stroke" or "Fill". */
  name: string;
  colour: ColourBlocksApi;
  onReturnFocus: () => void;
}

/**
 * The model strip and the value fields of the Picker tab (`specs/0022-color-management` R10,
 * criteria 83 to 88, UX notes U29): RGB, HSL, HSV or CMYK, one at a time for both blocks, three fields
 * to a row of 76 px, 8 px apart; row 2 is reserved, and under CMYK holds K, the profile's name,
 * Forget profile and Load CMYK profile…. The values, ranges and conversions are Rust's.
 */
export function ColourModelFields({ side, name, colour, onReturnFocus }: ColourModelFieldsProps) {
  const view = colour.models?.[side];
  if (!view) {
    return null;
  }
  const cmyk = view.model === "cmyk";
  const fields = view.fields.map((field, index) => (
    <ValueField
      key={field.name}
      label={field.label}
      name={field.name}
      text={field.text}
      bar={field.bar}
      mixed={field.mixed}
      resettable={false}
      noResetSlot
      width={76}
      unit={field.unit}
      valueNow={field.value}
      unitWords={unitWords(field.unit)}
      valueText={valueWords(field)}
      tipValue={shownValue(field)}
      help={HELP}
      valueMax={field.max}
      defaultText=""
      messages={FIELD_MESSAGES}
      onPreview={(p, grid) => colour.previewField(side, index, dragValue(p, field.max, grid))}
      onSettle={colour.settleField}
      onStep={(steps, grid) => colour.stepField(side, index, stepSize(steps, grid))}
      onReset={() => undefined}
      onSubmit={(text) => colour.submitField(side, index, text)}
      onReturnFocus={onReturnFocus}
    />
  ));
  const rows = (
    <div className="grid" style={{ gridTemplateColumns: "repeat(3, 76px)", columnGap: 8, rowGap: 8 }}>
      {fields.slice(0, 3)}
      {fields[3] ?? <span aria-hidden className="h-7" />}
      {cmyk ? (
        <>
          <Tooltip side="left" content={profileTip(view)}>
            <span
              data-profile-line=""
              className={`flex h-7 items-center truncate text-xs ${view.profile === null ? "text-[var(--panel-muted-fg)]" : ""}`}
              style={{ width: 96 }}
            >
              <span className="truncate">{profileLine(view)}</span>
            </span>
          </Tooltip>
          {/* Forget at x 184 to 212, Load at 216 to 244: the right end of the third column (U29). */}
          <div className="flex gap-1" style={{ width: 60, justifySelf: "end" }}>
            <ControlButton
              name="Forget profile"
              cause={view.profile === null ? "No profile loaded" : ""}
              icon={X}
              onPress={() => void colour.forgetProfile()}
              onReturnFocus={onReturnFocus}
            />
            <ControlButton
              name="Load CMYK profile…"
              cause=""
              icon={FileInput}
              keepFocus
              onPress={() => void colour.loadProfile(side)}
              onReturnFocus={onReturnFocus}
            />
          </div>
        </>
      ) : null}
    </div>
  );
  return (
    <div className="flex flex-col gap-2" data-colour-model={view.model}>
      <ToggleGroup<ColourModelName>
        label={`${name} color model`}
        options={OPTIONS}
        value={view.model}
        onChange={colour.setModel}
        itemWidth={60}
        itemHeight={26}
        onReturnFocus={onReturnFocus}
      />
      {cmyk ? (
        <div role="group" aria-label={view.group}>
          {rows}
        </div>
      ) : (
        rows
      )}
    </div>
  );
}
