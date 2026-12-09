import { OPACITY_CLICK_MIN_P, VALUE_FIELD_NAMES, VALUE_FIELD_SCALE_END } from "@/lib/sliderNames";
import { useHexEntry } from "@/hooks/useHexEntry";
import { useRef } from "react";

import { ColourBlock } from "@/components/panel/ColourBlock";
import { ColourPicker } from "@/components/panel/ColourPicker";
import { ColourTabsBlock } from "@/components/panel/ColourTabsBlock";
import { GradientBlock } from "@/components/panel/GradientBlock";
import { PaintRow } from "@/components/panel/PaintRow";
import { PatternBlock } from "@/components/panel/PatternBlock";
import { FILL_KIND_OPTIONS, FILL_OPTIONS } from "@/components/panel/styleOptions";
import { ToggleGroup } from "@/components/ui/toggle-group";
import { ValueField } from "@/components/panel/ValueField";
import { useRowsFocus } from "@/components/panel/useRowsFocus";
import type { GradientApi } from "@/hooks/useGradient";
import { useColourBlocksContext } from "@/hooks/useColourBlocks";
import type { StylePanelApi } from "@/hooks/useStylePanel";
import { pairOf, threadText } from "@/lib/colourBlocksView";

const PERCENT_MESSAGES = { percent: "Enter a number from 0 to 100" } as const;

interface FillSectionProps {
  panel: StylePanelApi;
  gradient: GradientApi;
  onReturnFocus: () => void;
}

/**
 * The fill section (`specs/0017-style-panel-rework` criteria 6, 15): the Fill
 * title with its None / Solid switch on one row, and under it Color, the
 * picker and Opacity, which are not in the tree while every edited fill is
 * off. A fill colour or opacity edit never turns a fill on; only the switch does.
 */
export function FillSection({ panel, gradient, onReturnFocus }: FillSectionProps) {
  const { view } = panel;
  const section = useRef<HTMLDivElement>(null);
  const hex = useRef<HTMLInputElement>(null);
  const hexEntry = useHexEntry(hex, onReturnFocus);
  const rowsFocus = useRowsFocus(view.fillRows, section);
  const colour = useColourBlocksContext();
  const shown = colour?.view ?? null;
  const { pattern } = panel;
  const gradientView = gradient.view;
  // The paint switch: Pattern only where offered (not for a text), Gradient where offered.
  const kindOptions = FILL_KIND_OPTIONS.filter(
    (option) =>
      (option.value !== "pattern" || pattern.offered) && (option.value !== "gradient" || gradientView.offered),
  );
  const kindValue = pattern.offered
    ? pattern.kind === "" || pattern.kind === "mixed"
      ? null
      : pattern.kind
    : gradientView.shown
      ? "gradient"
      : view.fillPaint === "on"
        ? "solid"
        : view.fillPaint === "off"
          ? "none"
          : null;
  const colourRows = (
    <div className="contents">
          <ColourBlock
            name="Fill"
            rgb={view.fillColor}
            hex={view.fillHex}
            hexMixed={view.fillHexMixed}
            opacity={view.fillOpacity}
            picking={view.pickTarget === "fill"}
            onPick={() => panel.beginPick("fill")}
            onSubmitHex={(text) => panel.setText("fill-color", text)}
            onReturnFocus={hexEntry.returnFocus}
            hexRef={hex}
            threadText={colour && shown ? threadText(shown.fill) : ""}
            pair={
              colour && shown
                ? { ...pairOf(shown.fill), onRestore: () => colour.restoreOld("fill") }
                : undefined
            }
          />
          {(() => {
            const picker = (
              <ColourPicker
                name="Fill"
                rgb={view.fillColor}
                mixed={view.fillColorMixed}
                hsvOf={panel.hsvOf}
                rgbOf={panel.rgbOf}
                onPreview={(hue, saturation, value) =>
                  panel.previewHsv("fill-color", hue, saturation, value)
                }
                onSettle={panel.settle}
                onOpenEntry={hexEntry.open}
              />
            );
            return colour && shown ? (
              <ColourTabsBlock side="fill" name="Fill" colour={colour} picker={picker} onReturnFocus={onReturnFocus} />
            ) : (
              picker
            );
          })()}
          <ValueField
            label="Opacity"
            name={VALUE_FIELD_NAMES.fillOpacity}
            text={view.fillOpacityText}
            bar={view.fillOpacityBar}
            mixed={view.fillOpacityMixed}
            resettable={view.fillOpacityResettable}
            unit="%"
            valueNow={view.fillOpacity}
            unitWords="percent"
            valueMax={VALUE_FIELD_SCALE_END.opacity}
            clickMinP={OPACITY_CLICK_MIN_P}
            defaultText={view.opacityDefaultText}
            messages={PERCENT_MESSAGES}
            onPreview={(p, grid) => panel.previewValue("fill-opacity", p, grid)}
            onSettle={panel.settle}
            onStep={(steps, grid) => panel.stepValue("fill-opacity", steps, grid)}
            onReset={() => panel.resetValue("fill-opacity")}
            onSubmit={(text) => panel.setText("fill-opacity", text)}
            onReturnFocus={onReturnFocus}
          />
    </div>
  );
  const kindRow = pattern.offered || gradientView.offered ? (
    <div className="flex h-7 items-center gap-2">
      <h3 className="w-[60px] shrink-0 text-xs font-semibold text-[var(--toolbar-icon)]">Fill</h3>
      <ToggleGroup
        label="Fill paint"
        options={kindOptions}
        value={kindValue}
        onChange={panel.setFillKind}
        itemWidth={44}
        onReturnFocus={onReturnFocus}
      />
    </div>
  ) : (
    <PaintRow
      title="Fill"
      groupLabel="Fill paint"
      options={FILL_OPTIONS}
      paint={view.fillPaint}
      onChange={panel.setFillPaint}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <div ref={section} data-style-section className="flex flex-col gap-2">
      {kindRow}
      {gradientView.skip !== "" && (
        <p data-gradient-skip className="text-xs text-[var(--panel-muted-fg)]">
          {gradientView.skip}
        </p>
      )}
      {gradientView.shown ? (
        <GradientBlock
          gradient={gradient}
          pickTarget={view.pickTarget}
          onPick={(index) => panel.beginPick(`stop-${index}`)}
          onReturnFocus={onReturnFocus}
        />
      ) : pattern.shown ? (
        <div className="contents" {...rowsFocus}>
          <PatternBlock panel={panel} onReturnFocus={onReturnFocus} colourRows={colourRows} />
        </div>
      ) : (
        view.fillRows && (
          <div className="contents" {...rowsFocus}>
            {colourRows}
          </div>
        )
      )}
    </div>
  );
}
