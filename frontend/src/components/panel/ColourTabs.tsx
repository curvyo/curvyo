import { useRef } from "react";
import type { KeyboardEvent } from "react";

import { type ColourTab, panelId, tabId } from "@/lib/colourTabs";
import { stripTarget } from "@/lib/swatchGridNav";

const TABS: readonly { id: ColourTab; label: string }[] = [
  { id: "picker", label: "Picker" },
  { id: "palette", label: "Palette" },
  { id: "history", label: "History" },
];

interface ColourTabsProps {
  /** "Stroke" or "Fill": names the strip and ties each tab to its panel. */
  name: string;
  idBase: string;
  tab: ColourTab;
  onChange: (tab: ColourTab) => void;
  onReturnFocus: () => void;
}


/**
 * The Picker, Palette and History strip of a colour block (`specs/0022-color-management` criterion
 * 1, UX notes U3): 28 px high, one Tab stop, Left and Right move and select without wrapping, Home
 * and End select the first and the last. A pointer press returns the focus to the canvas.
 */
export function ColourTabs({ name, idBase, tab, onChange, onReturnFocus }: ColourTabsProps) {
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  const selected = TABS.findIndex((entry) => entry.id === tab);
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    const target = stripTarget(event.key, selected, TABS.length);
    if (target === null) {
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    onChange(TABS[target].id);
    refs.current[target]?.focus();
  };
  return (
    <div
      role="tablist"
      aria-label={`${name} color`}
      className="flex h-7 w-[244px] shrink-0 overflow-hidden rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)]"
    >
      {TABS.map((entry, index) => {
        const on = entry.id === tab;
        return (
          <button
            key={entry.id}
            ref={(element) => {
              refs.current[index] = element;
            }}
            type="button"
            role="tab"
            id={tabId(idBase, entry.id)}
            aria-selected={on}
            aria-controls={panelId(idBase, entry.id)}
            tabIndex={on ? 0 : -1}
            onKeyDown={onKeyDown}
            onClick={(event) => {
              onChange(entry.id);
              if (event.detail > 0) {
                onReturnFocus();
              }
            }}
            className={`h-full flex-1 text-sm outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] ${
              index > 0 ? "border-l border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)]" : ""
            } ${
              on
                ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
                : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
            }`}
          >
            {entry.label}
          </button>
        );
      })}
    </div>
  );
}
