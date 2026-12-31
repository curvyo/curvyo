import { useRef, type KeyboardEvent } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { ANCHOR_KEYS, ANCHOR_NAMES, type AnchorKey, anchorFocusTarget } from "@/lib/outputView";

/**
 * The Anchor of Start (`specs/0140-laser-positioning` `ux-notes.md` LP21 to LP24): nine toggle
 * buttons in a 3 x 3 grid with the look of the design system's Reference control, at most one
 * pressed, none by default; the label and the pressed name to its right. Pressing the pressed one
 * releases it. One Tab stop (roving tabindex on the pressed one, else the first); arrows move the
 * focus without wrapping, Home and End go to the first and last; Space or Enter toggles on key
 * down, a held key once, and the focus stays. The rule is Rust's; this sends the press.
 */
export function AnchorGrid({
  pressed,
  onPress,
  onReturnFocus,
}: {
  pressed: AnchorKey | null;
  onPress: (key: AnchorKey | "") => void;
  onReturnFocus: () => void;
}) {
  const grid = useRef<HTMLDivElement>(null);
  const stop = pressed === null ? 0 : ANCHOR_KEYS.indexOf(pressed);
  const onKey = (event: KeyboardEvent<HTMLElement>, index: number) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      const key = ANCHOR_KEYS[index];
      if (!event.repeat) onPress(key === pressed ? "" : key);
      return;
    }
    const next = anchorFocusTarget(index, event.key);
    if (next === null) return;
    event.preventDefault();
    grid.current?.querySelectorAll<HTMLElement>("button")[next]?.focus();
  };
  return (
    <div className="flex items-center gap-2" data-anchor>
      <div ref={grid} role="group" aria-label="Anchor" className="grid shrink-0 grid-cols-3 gap-0.5">
        {ANCHOR_KEYS.map((key, index) => {
          const on = key === pressed;
          // The dot at the column and row of the point inside the 14 px square (5 px in, 14 px across).
          const dotX = 5 + (index % 3) * 7;
          const dotY = 5 + Math.floor(index / 3) * 7;
          return (
            <Tooltip key={key} side="bottom" content={ANCHOR_NAMES[key]}>
              <button
                type="button"
                aria-label={ANCHOR_NAMES[key]}
                aria-pressed={on}
                tabIndex={index === stop ? 0 : -1}
                data-anchor-key={key}
                onKeyDown={(event) => onKey(event, index)}
                onClick={(event) => {
                  // Keys toggle on key down, which cancels their click; a screen reader's click
                  // still toggles. Only a pointer press hands the focus back to the canvas.
                  onPress(on ? "" : key);
                  if (event.detail > 0) onReturnFocus();
                }}
                className={`flex size-6 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${
                  on
                    ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
                    : "text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
                }`}
              >
                <svg width="24" height="24" viewBox="0 0 24 24" aria-hidden>
                  <rect x="5" y="5" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1" />
                  <circle cx={dotX} cy={dotY} r="2" fill="currentColor" />
                </svg>
              </button>
            </Tooltip>
          );
        })}
      </div>
      <div className="flex min-w-0 flex-col">
        <span className="text-xs text-[var(--toolbar-icon)]">Anchor</span>
        <span className="truncate text-xs text-[var(--panel-muted-fg)]" aria-hidden>
          {pressed === null ? "None" : ANCHOR_NAMES[pressed]}
        </span>
      </div>
    </div>
  );
}
