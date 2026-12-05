import { ChevronDown, ChevronUp, type LucideIcon } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { createElement, type ElementType, useId, useRef, useState } from "react";
import { Tooltip } from "@/components/ui/tooltip";

/** One row of an inline pick list: a name and a muted detail at the right; a heading row
 * (`specs/0171` UX MP9) only names the group below it: no press, no focus, the arrows skip it. */
export interface PickRow {
  id: string;
  name: string;
  detail: string;
  /** A group heading, not a choice. */
  heading?: boolean;
  /** The heading's glyph. */
  icon?: ElementType;
}


/**
 * A full-width button that opens an inline list (no popup) under it (`specs/0100` criteria 15
 * and 25, the "Place clone on" pattern of `0099`): Enter or Space opens with focus on the first
 * row; Up, Down, Home and End move; Enter, Space or a press chooses; Escape closes, changes
 * nothing and returns focus to the button; Tab leaves and closes.
 */
export function InlinePickList({
  label,
  ariaLabel,
  rows,
  onPick,
  className,
  icon: Icon,
  onOpen,
  emptyNote,
}: {
  /** The symbol left of the label (`docs/ui-elements.md` §0 Icon rule). */
  icon?: LucideIcon;
  label: string;
  /** The button's accessible name when it differs from its label (`0160` UX 24.1). */
  ariaLabel?: string;
  rows: PickRow[];
  onPick: (id: string) => void;
  className: string;
  /** Called each time the list opens (the Serial port pick detects its ports afresh). */
  onOpen?: () => void;
  /** A muted line above the rows that no press chooses ("No ports found"). */
  emptyNote?: string;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  const options = () =>
    Array.from(listRef.current?.querySelectorAll<HTMLElement>("[role=option]") ?? []);
  const pick = (id: string) => {
    setOpen(false);
    onPick(id);
  };
  return (
    <>
      <button
        ref={button}
        type="button"
        className={className}
        aria-label={ariaLabel}
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => {
          setOpen(!open);
          if (!open) {
            onOpen?.();
            requestAnimationFrame(() => options()[0]?.focus());
          }
        }}
      >
        {Icon ? <Icon size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : null}
        {label}
        {open ? (
          <ChevronUp {...SMALL_GLYPH} aria-hidden />
        ) : (
          <ChevronDown {...SMALL_GLYPH} aria-hidden />
        )}
      </button>
      {open && (
        <div
          id={listId}
          ref={listRef}
          role="listbox"
          aria-label={label}
          className="max-h-[216px] overflow-y-auto rounded-[5px] p-1"
          style={{ background: "var(--toolbar-bg)" }}
          onKeyDown={(e) => {
            const all = options();
            const at = all.indexOf(document.activeElement as HTMLElement);
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              all[Math.max(0, Math.min(all.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
            } else if (e.key === "Home" || e.key === "End") {
              e.preventDefault();
              all[e.key === "Home" ? 0 : all.length - 1]?.focus();
            } else if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              setOpen(false);
              button.current?.focus();
            } else if (e.key === "Tab") {
              setOpen(false);
            }
          }}
        >
          {emptyNote ? <div className="px-2 py-1 text-xs text-[var(--panel-muted-fg)]">{emptyNote}</div> : null}
          {rows.map((row) =>
            row.heading ? (
              <div
                key={row.id}
                role="presentation"
                className="flex h-6 items-center gap-1 px-2 text-xs font-semibold text-[var(--panel-muted-fg)]"
              >
                {row.icon ? createElement(row.icon, { ...SMALL_GLYPH, "aria-hidden": true }) : null}
                {row.name}
              </div>
            ) : (
            <Tooltip key={row.id} side="bottom" content={row.name}>
              <div
                role="option"
                aria-selected={false}
                tabIndex={-1}
                className="flex min-h-9 cursor-default items-center gap-2 rounded-[5px] px-2 text-xs hover:bg-[var(--editor-accent-hover)] focus-visible:outline-2 focus-visible:outline-[var(--editor-accent)] pointer-coarse:min-h-11"
                onClick={() => pick(row.id)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    pick(row.id);
                  }
                }}
              >
                <span className="min-w-0 flex-1 truncate">{row.name}</span>
                <span className="tabular-nums text-[var(--panel-muted-fg)]">{row.detail}</span>
              </div>
            </Tooltip>
            ),
          )}
        </div>
      )}
    </>
  );
}
