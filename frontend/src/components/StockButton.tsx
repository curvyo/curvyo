import { Cuboid } from "lucide-react";
import { Tooltip } from "radix-ui";

import { GLYPH } from "@/components/ui/looks";
import { TOOLTIP_CLASS } from "@/components/ui/tooltip";
import { STOCK_NAME, type StockState } from "@/lib/stockText";

const BUTTON_CLASS =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)] aria-pressed:hover:bg-[var(--toolbar-icon-active-bg)]";

/**
 * The Stock toggle of the Select bar (`specs/5mrn-cnc-stock-on-canvas` criterion 1, `ux-notes.md`
 * section 2): on a CNC page, the last group of the bar, in the tree only while the selection is
 * one closed shape or the stock. Not pressed, a press converts it to the page's stock; pressed (the
 * stock is selected), a press releases it. One step each; the decision and the write are the
 * session's.
 */
export function StockButton({
  state,
  onToggle,
  onReturnFocus,
}: {
  state: StockState;
  onToggle: () => void;
  onReturnFocus: () => void;
}) {
  if (state === "hidden") {
    return null;
  }
  return (
    <Tooltip.Provider delayDuration={400}>
      <Tooltip.Root>
        <Tooltip.Trigger asChild>
          <button
            type="button"
            aria-label={STOCK_NAME}
            aria-pressed={state === "pressed"}
            data-select-command="stock"
            onClick={(event) => {
              onToggle();
              // `detail` is 0 for Space and Enter, 1 or more for a click.
              if (event.detail > 0) {
                onReturnFocus();
              }
            }}
            className={BUTTON_CLASS}
          >
            <Cuboid {...GLYPH} aria-hidden />
          </button>
        </Tooltip.Trigger>
        <Tooltip.Portal>
          <Tooltip.Content
            side="bottom"
            sideOffset={6}
            className={TOOLTIP_CLASS}
            style={{
              background: "var(--toolbar-bg)",
              color: "var(--toolbar-icon)",
              boxShadow: "var(--panel-elevation-shadow)",
            }}
          >
            {STOCK_NAME}
          </Tooltip.Content>
        </Tooltip.Portal>
      </Tooltip.Root>
    </Tooltip.Provider>
  );
}
