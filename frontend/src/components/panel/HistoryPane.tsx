import { useEffect, useState } from "react";

import { SwatchGrid } from "@/components/panel/SwatchGrid";
import type { ColourBlocksApi } from "@/hooks/useColourBlocks";
import type { ColourSide } from "@/lib/colourBlocksView";

interface HistoryPaneProps {
  side: ColourSide;
  colour: ColourBlocksApi;
  onReturnFocus: () => void;
}

type Which = "project" | "app";

/** One list: a 12 px caption, its 3-row grid or the line that names the empty state. */
function HistoryList({
  caption,
  label,
  captionId,
  hexes,
  followHex,
  onApply,
  onReturnFocus,
}: {
  caption: string;
  label: string;
  captionId: string;
  hexes: string[];
  followHex: string | null;
  onApply: (hex: string) => void;
  onReturnFocus: () => void;
}) {
  return (
    <div className="flex flex-col" role="group" aria-labelledby={captionId}>
      <p id={captionId} className="h-4 text-xs leading-4 text-[var(--panel-muted-fg)]">
        {caption}
      </p>
      <div className="mt-1" style={{ height: 72 }}>
        {hexes.length === 0 ? (
          <p className="pt-1 text-xs leading-4 text-[var(--panel-muted-fg)]">No colors yet.</p>
        ) : (
          <SwatchGrid
            label={label}
            entries={hexes.map((hex) => ({ hex, name: null }))}
            rows={3}
            followHex={followHex}
            onApply={(index) => onApply(hexes[index])}
            onReturnFocus={onReturnFocus}
          />
        )}
      </div>
    </div>
  );
}

/**
 * The History tab (`specs/0022-color-management` criteria 9 to 11, 59 to 63, UX notes U27): both
 * lists at once inside the 224 px, the project's on top ("This project", up to 24 colours saved in
 * the file) and the app's below ("All projects"), 3 rows each, no switch. A click or Enter applies
 * an entry with its alpha and records it in both; it moves to the front of both and the roving
 * position follows it in the list that was used.
 */
export function HistoryPane({ side, colour, onReturnFocus }: HistoryPaneProps) {
  const [applied, setApplied] = useState<{ hex: string; which: Which } | null>(null);
  // The tab was shown: another window's history shows (ADR 54aq decision 9).
  const { refresh } = colour;
  useEffect(() => {
    refresh();
  }, [refresh]);
  const view = colour.view;
  const apply = (which: Which) => (hex: string) => {
    setApplied({ hex, which });
    colour.applySwatch(side, hex);
  };
  return (
    <div className="flex flex-col" style={{ gap: 16 }}>
      <HistoryList
        caption="This project"
        label="Colors used in this project"
        captionId={`history-project-${side}`}
        hexes={view?.projectHistory ?? []}
        followHex={applied?.which === "project" ? applied.hex : null}
        onApply={apply("project")}
        onReturnFocus={onReturnFocus}
      />
      <HistoryList
        caption="All projects"
        label="Colors used in all projects"
        captionId={`history-app-${side}`}
        hexes={view?.history ?? []}
        followHex={applied?.which === "app" ? applied.hex : null}
        onApply={apply("app")}
        onReturnFocus={onReturnFocus}
      />
    </div>
  );
}
