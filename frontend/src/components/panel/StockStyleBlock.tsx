import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { SECTION_HEADING } from "@/components/ui/looks";
import type { StockStyle } from "@/lib/stockText";

/**
 * The Style tab's Stock block (`specs/5mrn-cnc-stock-on-canvas` criterion 5, `ux-notes.md` section
 * 4): in place of Paint, Stroke, Fill, Opacity and Markers while the stock alone is selected.
 * Thickness (0.1 mm to the Z travel) and Into the bed (0 to 2 mm), each change one step; a value
 * out of range keeps its text and the field message gives the range.
 */
export function StockStyleBlock({
  stock,
  onThickness,
  onIntoBed,
  onReturnFocus,
}: {
  stock: StockStyle;
  onThickness: (text: string) => string;
  onIntoBed: (text: string) => string;
  onReturnFocus: () => void;
}) {
  return (
    <section aria-label="Stock" className="flex flex-col gap-1">
      <h3 className={SECTION_HEADING}>Stock</h3>
      <SettingsValueField
        label="Thickness"
        name="Thickness, mm"
        value={stock.thickness}
        track={{ min: stock.thicknessMin, max: Math.max(stock.thicknessMin, stock.thicknessMax), step: 0.1, decimals: 1 }}
        unit="mm"
        unitWords="millimetres"
        width={228}
        onCommit={onThickness}
        onReturnFocus={onReturnFocus}
      />
      <SettingsValueField
        label="Into the bed"
        name="Into the bed, mm"
        value={stock.intoBed}
        track={{ min: 0, max: stock.intoBedMax, step: 0.1, decimals: 1 }}
        unit="mm"
        unitWords="millimetres"
        width={228}
        onCommit={onIntoBed}
        onReturnFocus={onReturnFocus}
      />
    </section>
  );
}
