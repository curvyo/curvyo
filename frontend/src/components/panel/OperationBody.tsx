import { SwatchBook } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { useLayoutEffect, useRef } from "react";

import { ImageSettingsGroup } from "@/components/panel/ImageSettingsGroup";
import { PicturesPart } from "@/components/panel/PicturesPart";
import { OperationOptionsPart, OptionFieldView } from "@/components/panel/OperationOptionsPart";
import { OperationSettingsBlock } from "@/components/panel/OperationSettingsBlock";
import { OperationPathGroup } from "@/components/panel/OperationPathPart";
import { OperationItemPart, OperationTabsGroup } from "@/components/panel/OperationTabsPart";
import type { OperationSettingsApi } from "@/hooks/useOperationSettings";
import type { OperationToolsApi } from "@/hooks/useOperationTools";
import { INTERVAL_FIELD, optionText } from "@/lib/operationOptionRows";
import type { PickMaterial } from "@/lib/operationSettingsView";
import type { OperationRow, TabChip } from "@/lib/operationsView";

interface OperationBodyProps {
  row: OperationRow;
  pick: readonly PickMaterial[];
  settings: OperationSettingsApi;
  tools: OperationToolsApi;
  onEditMaterial: (id: string) => void;
  /** Escape or Enter in a field, a pick or a switch: the keyboard goes back to the row. */
  onReturnToRow: () => void;
  /** The row's key, given back with the height so the list knows which body was measured. */
  rowKey: string;
  /** The body's height once drawn, for the window's one tall item (`ux-notes.md` 6.1). */
  onHeight: (key: string, height: number) => void;
  /** The width chip of the current tab handle (`specs/0139` criterion 6); `null` without one. */
  tabChip?: TabChip | null;
}

/**
 * The body of the unfolded row (`specs/0111-laser-operation-tools` `ux-notes.md` 6): the upper
 * part is the Settings block of `0028` with Interval beside Passes for the hatching kinds; under
 * a hairline the lower part holds the operation-only settings; an Image row ends in its Pictures
 * part (`specs/cb8k` slice 4).
 */
export function OperationBody({ row, pick, settings, tools, onEditMaterial, onReturnToRow, rowKey, onHeight, tabChip = null }: OperationBodyProps) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const element = box.current;
    if (!element) return undefined;
    const report = () => onHeight(rowKey, Math.ceil(element.getBoundingClientRect().height));
    report();
    const observer = new ResizeObserver(report);
    observer.observe(element);
    return () => observer.disconnect();
  }, [onHeight, rowKey]);
  const image = row.settings?.options?.image ?? null;
  const intervalMm = row.settings?.intervalMm ?? null;
  const interval =
    intervalMm === null ? undefined : (
      <OptionFieldView
        field={{ ...INTERVAL_FIELD, shown: optionText(intervalMm) }}
        row={row}
        tools={tools}
        onReturnFocus={onReturnToRow}
      />
    );
  return (
    <div
      ref={box}
      data-row-body=""
      onKeyDown={(event) => {
        // Escape in the body (outside a field, which reverts and hands the focus back itself).
        if (event.key === "Escape" && !(event.target instanceof HTMLInputElement)) {
          event.preventDefault();
          event.stopPropagation();
          onReturnToRow();
        }
      }}
      className="ml-3 flex flex-col gap-1 pb-2 pr-1 pt-1"
    >
      <OperationSettingsBlock
        embedded
        rows={[row]}
        pick={pick}
        api={settings}
        onEditMaterial={onEditMaterial}
        onReturnFocus={onReturnToRow}
        interval={interval}
        noPick={row.source?.cell === true}
      />
      {row.source ? (
        <p className="flex min-h-4 items-start gap-1 text-[11px] text-[var(--panel-muted-fg)]">
          <SwatchBook {...SMALL_GLYPH} aria-hidden className="mt-px shrink-0" />
          <span>{row.source.text}</span>
        </p>
      ) : null}
      {image ? <ImageSettingsGroup row={row} image={image} tools={tools} onReturnFocus={onReturnToRow} /> : null}
      <OperationOptionsPart row={row} tools={tools} onReturnFocus={onReturnToRow} />
      <OperationTabsGroup row={row} tools={tools} onReturnFocus={onReturnToRow} />
      <OperationPathGroup row={row} tools={tools} onReturnFocus={onReturnToRow} />
      <OperationItemPart row={row} chip={tabChip} tools={tools} onReturnFocus={onReturnToRow} />
      {/* Last, so opening a picture moves nothing above it (`specs/cb8k` criterion 31). */}
      {row.pictures ? <PicturesPart row={row} part={row.pictures} onReturnToRow={onReturnToRow} /> : null}
    </div>
  );
}
