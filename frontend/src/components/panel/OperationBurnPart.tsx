import { WandSparkles } from "lucide-react";
import { useLayoutEffect, useRef } from "react";

import { OverrideRow } from "@/components/panel/CloneBlock";
import { BurnGlyph } from "@/components/panel/OperationGlyphs";
import { IconButton } from "@/components/ui/icon-button";
import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import type { OperationToolsApi } from "@/hooks/useOperationTools";
import { BURN_VALUES, type BurnValue, type OperationRow } from "@/lib/operationsView";

const NAMES: Record<BurnValue, string> = { path: "Path", stroke: "Stroke", both: "Both" };

/** The three segments: glyph and word, 64 px each (`ux-notes.md` 2.2). */
function options(marked: readonly BurnValue[]): ToggleOption<BurnValue>[] {
  return BURN_VALUES.map((value) => ({
    value,
    label: NAMES[value],
    text: NAMES[value],
    tooltip: marked.includes(value) ? `${NAMES[value]}\nDefault` : NAMES[value],
    icon: <BurnGlyph value={value} />,
  }));
}

/**
 * The Burns row of an unfolded row of every kind but Image (`specs/0166` criterion 4, `ux-notes.md` 2):
 * the muted label over the strip; unset, the values the items get by default show the Default
 * look; set, the Automatic burn button returns the row to unset.
 */
export function OperationBurnRow({ row, tools, onReturnFocus }: { row: OperationRow; tools: OperationToolsApi; onReturnFocus: () => void }) {
  const burn = row.burn;
  const strip = useRef<HTMLDivElement>(null);
  const handOver = useRef(false);
  // The Automatic button vanishes on a keyboard press: focus goes to the strip's first Default-look
  // item (`ux-notes.md` 9, "a control that disappears hands focus to the control before it").
  useLayoutEffect(() => {
    if (!handOver.current || burn?.value !== null) return;
    handOver.current = false;
    const items = strip.current?.querySelectorAll<HTMLElement>('[role="radio"]');
    (strip.current?.querySelector<HTMLElement>('[role="radio"][aria-description="Default"]') ?? items?.[0])?.focus();
  });
  if (burn === null) return null;
  return (
    <div className="flex flex-col gap-1">
      <span className="flex h-6 items-center text-xs text-[var(--panel-muted-fg)]">Burns</span>
      <div ref={strip} className="flex items-center gap-1">
        <ToggleGroup
          label="Burns"
          options={options(burn.value === null ? burn.defaults : [])}
          value={burn.value}
          marked={burn.value === null ? burn.defaults : []}
          onChange={(value) => tools.setBurn(row.id, value)}
          itemWidth={64}
          onReturnFocus={onReturnFocus}
        />
        <div className="size-7 shrink-0">
          {burn.value !== null ? (
            <Tooltip side="left" content={"Automatic burn\nStroke for width-profile paths, Path for the rest"}>
              <IconButton
                icon={WandSparkles}
                aria-label="Automatic burn"
                onClick={(event) => {
                  tools.setBurn(row.id, null);
                  if (event.detail > 0) onReturnFocus();
                  else handOver.current = true;
                }}
              />
            </Tooltip>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/**
 * The Burns rows of the item part (`specs/0166` criterion 5, `ux-notes.md` 3.2): the pill
 * Operation's | Own and the strip; following the operation, the values the items burn by show the
 * Default look.
 */
export function OperationItemBurnRows({ row, tools, onReturnFocus }: { row: OperationRow; tools: OperationToolsApi; onReturnFocus: () => void }) {
  const item = row.itemBurn;
  if (item === null) return null;
  const pressed = item.own === true ? item.value : null;
  const marked = pressed === null ? item.values : [];
  return (
    <>
      <OverrideRow
        label="Burns"
        segments={[
          { own: false, label: "Operation's", name: "Operation's", title: "Operation's" },
          { own: true, label: "Own", name: "Own", title: "Own" },
        ]}
        state={item.own === null ? "mixed" : item.own ? "own" : "original"}
        onSet={(own) => tools.setItemBurnOwn(row.id, own)}
        onReturnFocus={onReturnFocus}
        onPressedAt={() => undefined}
      />
      <ToggleGroup
        label="Own burn"
        options={options(marked)}
        value={pressed}
        marked={marked}
        onChange={(value) => tools.setItemBurn(row.id, value)}
        itemWidth={64}
        onReturnFocus={onReturnFocus}
      />
    </>
  );
}
