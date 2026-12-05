import { ChevronDown, ChevronUp, type LucideIcon } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { createElement, type ElementType, useId, useRef, useState } from "react";
import { Tooltip } from "@/components/ui/tooltip";
import { groupRuns, isTypeAheadKey, nextByLetter, openingIndex } from "@/lib/qrContentView";

/** One row of an inline pick list: a name and a muted detail at the right. A heading row
 * (`specs/0171` UX MP9) only names the group below it: no press, no focus, the arrows skip it. A list
 * whose rows carry `group`, `icon` or `selected` (the Content type of a QR code,
 * `specs/0170-qr-studio`) draws group captions, a symbol per row and the chosen row marked; a list
 * without them draws what it always did. */
export interface PickRow {
  id: string;
  name: string;
  detail: string;
  /** A group heading, not a choice (`specs/0171`). */
  heading?: boolean;
  /** The caption of the group the row sits under (a non-focusable line above its run of rows). */
  group?: string;
  /** The heading's glyph, or the symbol left of a row's name (16 px). */
  icon?: ElementType;
  /** The row is the chosen one: `aria-selected`, the selected look, and the list opens on it. */
  selected?: boolean;
}


/**
 * A full-width button that opens an inline list (no popup) under it (`specs/0100` criteria 15
 * and 25, the "Place clone on" pattern of `0099`): Enter or Space opens with focus on the chosen
 * row, else the first; Up, Down, Home and End move; a letter jumps to the next row starting with
 * it; Enter, Space or a press chooses; Escape closes, changes nothing and returns focus to the
 * button; Tab leaves and closes.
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
  listClassName,
  name,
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
  /** The class of the open list when it differs from the default (a 244 px list under a 72 px button). */
  listClassName?: string;
  /** The button's `data-pick-list` name, for a caller that finds it again (focus after a pick). */
  name?: string;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  // A list with group captions draws 28 px rows (UX notes of `0170` section 2); the others keep 36.
  const grouped = rows.some((row) => row.group !== undefined && row.group !== "");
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
        data-pick-list={name}
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => {
          setOpen(!open);
          if (!open) {
            onOpen?.();
            requestAnimationFrame(() => options()[openingIndex(rows.filter((row) => !row.heading).map((row) => row.selected === true))]?.focus());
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
          className={listClassName ?? "max-h-[216px] overflow-y-auto rounded-[5px] p-1"}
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
            } else if (isTypeAheadKey(e.key, e.ctrlKey, e.altKey, e.metaKey)) {
              // First-letter type-ahead: the next row starting with it (UX notes of `0170` section 2).
              const names = all.map((option) => option.textContent ?? "");
              const to = nextByLetter(names, at, e.key);
              if (to !== at) {
                e.preventDefault();
                all[to]?.focus();
              }
            }
          }}
        >
          {emptyNote ? <div className="px-2 py-1 text-xs text-[var(--panel-muted-fg)]">{emptyNote}</div> : null}
          {groupRuns(rows).map((run) => {
            const items = run.rows.map((row) => {
              if (row.heading) {
                return (
                  <div
                    key={row.id}
                    role="presentation"
                    className="flex h-6 items-center gap-1 px-2 text-xs font-semibold text-[var(--panel-muted-fg)]"
                  >
                    {row.icon ? createElement(row.icon, { ...SMALL_GLYPH, "aria-hidden": true }) : null}
                    {row.name}
                  </div>
                );
              }
              const Symbol = row.icon;
              return (
                <Tooltip key={row.id} side="bottom" content={row.name}>
                  <div
                    role="option"
                    aria-selected={row.selected === true}
                    tabIndex={-1}
                    className={`flex ${grouped ? "min-h-7" : "min-h-9"} cursor-default items-center gap-2 rounded-[5px] px-2 text-xs hover:bg-[var(--editor-accent-hover)] focus-visible:outline-2 focus-visible:outline-[var(--editor-accent)] pointer-coarse:min-h-11 ${row.selected ? "bg-[var(--value-fill)] shadow-[inset_3px_0_0_var(--editor-accent)]" : ""}`}
                    onClick={() => pick(row.id)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        pick(row.id);
                      }
                    }}
                  >
                    {Symbol ? <Symbol size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="shrink-0" /> : null}
                    <span className="min-w-0 flex-1 truncate">{row.name}</span>
                    <span className="tabular-nums text-[var(--panel-muted-fg)]">{row.detail}</span>
                  </div>
                </Tooltip>
              );
            });
            return run.caption === "" ? (
              items
            ) : (
              <div key={run.caption} role="group" aria-label={run.caption}>
                <div aria-hidden="true" className="flex h-6 items-center px-2 text-[11px] text-[var(--panel-muted-fg)]">
                  {run.caption}
                </div>
                {items}
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}
