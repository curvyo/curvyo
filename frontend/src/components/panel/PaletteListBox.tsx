import { Lock, Paperclip, Split } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { SMALL_GLYPH } from "@/components/ui/looks";
import { TooltipText } from "@/components/panel/TooltipText";
import { Tooltip } from "@/components/ui/tooltip";
import { type PaletteView, isConflictCopy, paletteTooltipLines } from "@/lib/colourBlocksView";
import { LIST_VIEW_ROWS, listTarget } from "@/lib/swatchGridNav";

const ROW = 28;

/** The accessible name of a row: the name, and what makes it special (conflict copy, provided,
 * in this project). */
function optionLabel(palette: PaletteView): string {
  if (palette.origin !== "library") {
    return `${palette.name}, ${palette.cause}`;
  }
  return isConflictCopy(palette.name) ? `${palette.name}, conflict copy` : palette.name;
}

interface PaletteListBoxProps {
  id: string;
  palettes: PaletteView[];
  active: string | null;
  /** A palette was picked; `fromKey` says by Enter or Space. */
  onPick: (id: string, fromKey: boolean) => void;
  /** Escape or Tab: closes without a change. */
  onClose: (focusButton: boolean) => void;
}

/**
 * The palette list (`specs/0022-color-management` criterion 50, UX notes U22): a `role="listbox"`
 * that replaces the palette row, the grid and the colour row in place, 188 px high, rows of 28 px
 * with the entry count right-aligned. Up, Down, Home, End, Page Up, Page Down move, a letter jumps
 * to the next name that starts with it, Enter or Space picks, Escape closes.
 */
export function PaletteListBox({ id, palettes, active, onPick, onClose }: PaletteListBoxProps) {
  const start = Math.max(0, palettes.findIndex((palette) => palette.id === active));
  const [focused, setFocused] = useState(start);
  // Captions only where there is more than one group (UX notes U22).
  const grouped = new Set(palettes.map((palette) => palette.group)).size > 1;
  // Consecutive rows of one group (the session lists each group in one run).
  const runs: { group: string; indices: number[] }[] = [];
  palettes.forEach((palette, index) => {
    const last = runs[runs.length - 1];
    if (last && last.group === palette.group) {
      last.indices.push(index);
    } else {
      runs.push({ group: palette.group, indices: [index] });
    }
  });
  const box = useRef<HTMLDivElement>(null);
  // Opening moves the focus to the active row, else the first, and scrolls it into view.
  useEffect(() => {
    box.current?.focus();
    box.current?.querySelector<HTMLElement>(`[data-row="${start}"]`)?.scrollIntoView({ block: "nearest" });
  }, [start]);
  const move = (to: number) => {
    setFocused(to);
    box.current?.querySelector<HTMLElement>(`[data-row="${to}"]`)?.scrollIntoView({ block: "nearest" });
  };
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    event.stopPropagation();
    const target = listTarget(event.key, focused, palettes.length);
    if (target !== null) {
      event.preventDefault();
      move(target);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      if (palettes[focused]) {
        onPick(palettes[focused].id, true);
      }
    } else if (event.key === "Escape") {
      event.preventDefault();
      onClose(true);
    } else if (event.key === "Tab") {
      onClose(false);
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      // Type-ahead: the next name that starts with the letter, after the focused row.
      const letter = event.key.toLowerCase();
      const order = [...palettes.keys()].map((n) => (n + focused + 1) % palettes.length);
      const hit = order.find((n) => palettes[n].name.toLowerCase().startsWith(letter));
      if (hit !== undefined) {
        event.preventDefault();
        move(hit);
      }
    }
  };
  return (
    <div
      ref={box}
      id={id}
      role="listbox"
      aria-label="Palettes"
      aria-activedescendant={palettes[focused] ? `${id}-${palettes[focused].id}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
      className="overflow-y-auto outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
      style={{ height: ROW * LIST_VIEW_ROWS + 20, width: 256, marginRight: -12, overscrollBehavior: "contain" }}
    >
      {runs.map((run) => {
        const rows = run.indices.map((index) => {
          const palette = palettes[index];
          const on = palette.id === active;
          const lines = paletteTooltipLines(palette, false);
          const row = (
            <div
              id={`${id}-${palette.id}`}
              data-row={index}
              role="option"
              aria-label={optionLabel(palette)}
              aria-selected={on}
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => onPick(palette.id, false)}
              className={`flex items-center gap-1 pl-2 hover:bg-[var(--editor-accent-hover)] ${
                on ? "border-l-[3px] border-[var(--accent)] bg-[var(--value-fill)]" : ""
              } ${index === focused ? "ring-1 ring-inset ring-[var(--editor-accent)]" : ""}`}
              style={{ height: ROW, width: 244 }}
            >
              {isConflictCopy(palette.name) ? (
                <Split {...SMALL_GLYPH} aria-hidden className="shrink-0" />
              ) : null}
              {palette.origin === "provided" ? <Lock {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
              {palette.origin === "project" ? <Paperclip {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
              <span className="min-w-0 flex-1 truncate text-sm">{palette.name}</span>
              <span className="shrink-0 pr-2 text-xs tabular-nums text-[var(--panel-muted-fg)]">
                {palette.entries.length}
              </span>
            </div>
          );
          return (
            <Tooltip key={palette.id} side="left" content={lines ? <TooltipText lines={lines} /> : ""}>
              {row}
            </Tooltip>
          );
        });
        // A caption names its group for screen readers through the group, as the QR Type pick does.
        return grouped ? (
          <div key={run.group} role="group" aria-label={run.group}>
            <div aria-hidden="true" className="pl-2 pt-1 text-xs text-[var(--panel-muted-fg)]" style={{ height: 20, width: 244 }}>
              {run.group}
            </div>
            {rows}
          </div>
        ) : (
          rows
        );
      })}
    </div>
  );
}
