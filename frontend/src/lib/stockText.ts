// The words and states of a CNC page's stock controls (`specs/5mrn-cnc-stock-on-canvas` criteria 1
// and 8, `ux-notes.md` section 2).

/** The Stock toggle's state as the session reports it. */
export type StockState = "hidden" | "off" | "pressed";

/** The session's code read as a state; anything unknown hides the toggle. */
export function readStockState(code: string): StockState {
  return code === "off" || code === "pressed" ? code : "hidden";
}

/** The toggle's name and tooltip. */
export const STOCK_NAME = "Stock";

/** The context-menu item: "Convert to stock", or "Release stock" on the stock. */
export function stockMenuLabel(state: StockState): string {
  return state === "pressed" ? "Release stock" : "Convert to stock";
}

/** The selected stock's numbers (`specs/5mrn-cnc-stock-on-canvas` criterion 5). */
export interface StockStyle {
  thickness: number;
  thicknessMin: number;
  thicknessMax: number;
  intoBed: number;
  intoBedMax: number;
}

/** The session's Stock block JSON, `null` unless the stock alone is selected. */
export function readStockStyle(json: string | undefined): StockStyle | null {
  if (!json) return null;
  try {
    const value = JSON.parse(json) as StockStyle | null;
    return value && typeof value.thickness === "number" ? value : null;
  } catch {
    return null;
  }
}
