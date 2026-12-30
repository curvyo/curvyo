import { useRef, type KeyboardEvent } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { ANCHOR_KEYS, ANCHOR_NAMES, type AnchorKey } from "@/lib/outputView";

/**
 * The Anchor of Start (`specs/0140-laser-positioning` `ux-notes.md` LP21 to LP24): nine toggle
 * buttons in a 3 x 3 grid, at most one pressed, none by default. Pressing the pressed one releases
 * it. One Tab stop (roving tabindex on the pressed one, else the first); arrows move without
 * wrapping, Home and End go to the first and last. The rule is Rust's; this sends the press.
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
  const focusAt = (index: number) => grid.current?.querySelectorAll<HTMLElement>("button")[index]?.focus();
  const onKey = (event: KeyboardEvent<HTMLElement>, index: number) => {
    const col = index % 3;
    const row = Math.floor(index / 3);
    let next: number | null = null;
    if (event.key === "ArrowLeft" && col > 0) next = index - 1;
    else if (event.key === "ArrowRight" && col < 2) next = index + 1;
    else if (event.key === "ArrowUp" && row > 0) next = index - 3;
    else if (event.key === "ArrowDown" && row < 2) next = index + 3;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = ANCHOR_KEYS.length - 1;
    else if (!event.key.startsWith("Arrow")) return;
    event.preventDefault();
    if (next !== null) focusAt(next);
  };
  return (
    <div className="flex items-center gap-2" data-anchor>
      <span className="text-xs text-[var(--panel-muted-fg)]">Anchor</span>
      <span className="flex-1 text-right text-[11px] text-[var(--panel-muted-fg)]" aria-hidden>
        {pressed === null ? "None" : ANCHOR_NAMES[pressed]}
      </span>
      <div
        ref={grid}
        role="group"
        aria-label="Anchor"
        className="grid grid-cols-3 gap-0.5 rounded-[5px] border border-[var(--field-border)] bg-white p-0.5"
      >
        {ANCHOR_KEYS.map((key, index) => {
          const on = key === pressed;
          return (
            <Tooltip key={key} side="left" content={ANCHOR_NAMES[key]}>
              <button
                type="button"
                aria-label={ANCHOR_NAMES[key]}
                aria-pressed={on}
                tabIndex={index === stop ? 0 : -1}
                data-anchor-key={key}
                onKeyDown={(event) => onKey(event, index)}
                onClick={() => {
                  onPress(on ? "" : key);
                  onReturnFocus();
                }}
                className={`flex size-5 items-center justify-center rounded-[3px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${on ? "bg-[var(--value-fill)]" : "hover:bg-[var(--editor-accent-hover)]"}`}
              >
                <span
                  className={`size-1.5 rounded-full ${on ? "bg-[var(--editor-accent)]" : "bg-[var(--panel-muted-fg)]"}`}
                  aria-hidden
                />
              </button>
            </Tooltip>
          );
        })}
      </div>
    </div>
  );
}
