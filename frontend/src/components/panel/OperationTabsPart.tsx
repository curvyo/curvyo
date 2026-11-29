import { RotateCcw, SquareDashed } from "lucide-react";
import { GLYPH } from "@/components/ui/looks";

import { OverrideRow } from "@/components/panel/CloneBlock";
import { EntryField } from "@/components/panel/EntryField";
import { OperationItemBurnRows } from "@/components/panel/OperationBurnPart";
import { OptionFieldView } from "@/components/panel/OperationOptionsPart";
import { OperationItemPathRows } from "@/components/panel/OperationPathPart";
import { TabsGlyph } from "@/components/panel/OperationGlyphs";
import { Tooltip } from "@/components/ui/tooltip";
import type { OperationToolsApi } from "@/hooks/useOperationTools";
import { TAB_FIELDS, optionText } from "@/lib/operationOptionRows";
import type { OperationRow, TabChip } from "@/lib/operationsView";
import { CHIP_IS_MESSAGE, outcomeOf, typedNumber } from "@/lib/settingsFieldText";
import { ToggleButton } from "@/components/ui/toggle-button";

const HAIRLINE = { background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" };

/**
 * The Tabs group of an unfolded Cut or Cut-out row (`specs/0139` criteria 1 to 3, `ux-notes.md`
 * 2): the heading, Count and Width, the muted placed line when some path gets fewer tabs, and
 * Skip inner shapes. Absent on every other kind (hidden, not disabled).
 */
export function OperationTabsGroup({ row, tools, onReturnFocus }: { row: OperationRow; tools: OperationToolsApi; onReturnFocus: () => void }) {
  const tabs = row.settings?.options?.tabs ?? null;
  if (tabs === null) return null;
  const [count, width] = TAB_FIELDS as [(typeof TAB_FIELDS)[number], (typeof TAB_FIELDS)[number]];
  return (
    <div className="flex flex-col gap-1">
      <div aria-hidden className="my-1 h-px" style={HAIRLINE} />
      <div className="flex h-6 items-center gap-1 text-xs font-semibold text-[var(--toolbar-icon)]">
        <TabsGlyph size={14} />
        Tabs
      </div>
      <div className="flex flex-wrap gap-1">
        <OptionFieldView field={{ ...count, shown: String(tabs.count) }} row={row} tools={tools} onReturnFocus={onReturnFocus} />
        <OptionFieldView field={{ ...width, shown: optionText(tabs.widthMm) }} row={row} tools={tools} onReturnFocus={onReturnFocus} />
      </div>
      {tabs.placed !== null ? <p className="text-xs text-[var(--panel-muted-fg)]">{tabs.placed}</p> : null}
      <ToggleButton icon={SquareDashed}
        label="Skip inner shapes"
        pressed={tabs.skipInner}
        onPressedChange={(on) => tools.edit(row.id, "tab_skip_inner", on ? 1 : 0)}
        onReturnFocus={onReturnFocus}
      />
    </div>
  );
}

/**
 * The item part of an unfolded row (`specs/0139` criteria 5, 6, 19 to 21; `specs/0166` criterion 5,
 * `ux-notes.md` 3): the Burns rows first (every kind but Image), then on a Cut or Cut-out the Tabs
 * pill "Operation's | Own" with its readout for the selected items,
 * while a tab handle is current its Width field with the reset to the operation's width, then the
 * Path options, Start and Direction rows.
 */
export function OperationItemPart({
  row,
  chip,
  tools,
  onReturnFocus,
}: {
  row: OperationRow;
  chip: TabChip | null;
  tools: OperationToolsApi;
  onReturnFocus: () => void;
}) {
  const item = row.itemTabs;
  if (item === null && row.itemBurn === null) return null;
  return (
    <div
      role="group"
      aria-label={`Selected items in ${row.name}`}
      // Room under the Width field for its message chip, which hangs below the field and would
      // be cut off at the end of the list otherwise.
      className={`flex flex-col gap-1 ${chip ? "pb-7" : ""}`}
    >
      <div aria-hidden className="my-1 h-px" style={HAIRLINE} />
      <OperationItemBurnRows row={row} tools={tools} onReturnFocus={onReturnFocus} />
      {item === null ? null : <ItemTabRows row={row} item={item} chip={chip} tools={tools} onReturnFocus={onReturnFocus} />}
    </div>
  );
}

/** The Tabs pill, readout and width chip of the item part, then its path rows (`specs/0139`). */
function ItemTabRows({
  row,
  item,
  chip,
  tools,
  onReturnFocus,
}: {
  row: OperationRow;
  item: NonNullable<OperationRow["itemTabs"]>;
  chip: TabChip | null;
  tools: OperationToolsApi;
  onReturnFocus: () => void;
}) {
  return (
    <>
      <OverrideRow
        label="Tabs"
        segments={[
          { own: false, label: "Operation's", name: "Operation's", title: "Operation's" },
          { own: true, label: "Own", name: "Own", title: "Own" },
        ]}
        state={item.own === null ? "mixed" : item.own ? "own" : "original"}
        onSet={(own) => tools.setTabsOwn(row.id, own)}
        onReturnFocus={onReturnFocus}
        onPressedAt={() => undefined}
      />
      <p className="text-xs text-[var(--panel-muted-fg)]">{item.readout}</p>
      {chip ? (
        <div className="flex items-center gap-1">
          <EntryField
            label="Tab width, millimetres"
            prefix="Width"
            shown={optionText(chip.widthMm)}
            mixed={false}
            suffix="mm"
            width={128}
            gutter={32}
            messageFromLeft
            commitOnBlur
            inputMode="decimal"
            onSubmit={(text) => {
              const mm = typedNumber(text);
              return Number.isFinite(mm) ? outcomeOf(tools.setTabWidth(mm)) : outcomeOf("Enter a number.");
            }}
            messages={CHIP_IS_MESSAGE}
            onReturnFocus={onReturnFocus}
          />
          {chip.ownWidth ? (
            <Tooltip side="left" content="Operation's width">
              <button
                type="button"
                tabIndex={-1}
                aria-label="Operation's width"
                onClick={() => {
                  tools.setTabWidth(null);
                  onReturnFocus();
                }}
                className="flex size-7 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
              >
                <RotateCcw {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          ) : null}
        </div>
      ) : null}
      <OperationItemPathRows row={row} tools={tools} onReturnFocus={onReturnFocus} />
    </>
  );
}
