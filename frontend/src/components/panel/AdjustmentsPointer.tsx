import { ArrowRight, TriangleAlert } from "lucide-react";
import { useId } from "react";

import { Button } from "@/components/ui/button";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { AdjustPointer } from "@/lib/picturesView";

/**
 * The Style tab's read-only Adjustments group (`specs/cb8k-image-sharpen` criterion 37,
 * `ux-notes.md` §8.6): the picture's summary, where it burns, and the jump to its row on the
 * laser page. No editable control: the block lives on the Image operation.
 */
export function AdjustmentsPointer({ pointer, onShow }: { pointer: AdjustPointer; onShow: () => void }) {
  const headingId = useId();
  return (
    <div role="group" aria-labelledby={headingId} data-adjust-pointer="" className="flex flex-col">
      <h3 id={headingId} className="flex h-7 items-center text-sm font-semibold text-[var(--toolbar-icon)]">
        Adjustments
      </h3>
      <Tooltip side="left" content={pointer.summary}>
        <p className="flex h-4 min-w-0 items-center gap-1 text-[13px] text-[var(--toolbar-icon)]">
          {pointer.stale ? <TriangleAlert {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
          <span className="min-w-0 truncate">{pointer.summary}</span>
        </p>
      </Tooltip>
      <p className="h-4 truncate text-xs text-[var(--panel-muted-fg)]">{pointer.line}</p>
      {pointer.button ? (
        <Button icon={ArrowRight} className="mt-1 w-full" aria-label={pointer.button.name} onClick={onShow}>
          {pointer.button.text}
        </Button>
      ) : null}
    </div>
  );
}
