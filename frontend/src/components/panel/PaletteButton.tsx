import { ChevronDown, ChevronUp, Lock, Paperclip, Split } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, Ref } from "react";

import { TooltipText } from "@/components/panel/TooltipText";
import { Tooltip } from "@/components/ui/tooltip";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { type PaletteView, isConflictCopy, paletteTooltipLines } from "@/lib/colourBlocksView";

const RING = "outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

interface PaletteButtonProps {
  /** The active palette, `null` when none is. */
  active: PaletteView | null;
  open: boolean;
  listId: string;
  onToggle: () => void;
  /** F2 on the closed button: Rename palette. */
  onRename: () => void;
  /** Delete on the closed button: arms Delete palette. */
  onDelete: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
  /** The palette whose Delete is armed. */
  armed: boolean;
}

/**
 * The palette button (`specs/0022-color-management` criteria 13, 50, UX notes U22): the inline pick
 * button of the Generator preset row, 212 px, the active palette's name cut with an ellipsis and a
 * chevron. It opens the list in place; closed, F2 renames and Delete arms the deletion.
 */
export function PaletteButton({ active, open, listId, onToggle, onRename, onDelete, buttonRef, armed }: PaletteButtonProps) {
  const text = useRef<HTMLSpanElement>(null);
  const [cut, setCut] = useState(false);
  // Measured when the name changes, never on focus: the tooltip wrapper that a cut name adds
  // would remount the button under the keyboard focus.
  const name = active?.name ?? "";
  useLayoutEffect(() => {
    const element = text.current;
    setCut(element !== null && element.scrollWidth > element.clientWidth);
  }, [name]);
  // The name when cut or marked, and the mark muted on a second line (criterion 73, UX notes U26).
  const lines = active ? paletteTooltipLines(active, cut) : null;
  const tip = lines ? <TooltipText lines={lines} /> : "";
  const onKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (open) {
      return;
    }
    if (event.key === "ArrowDown" || (event.altKey && event.key === "ArrowDown")) {
      event.preventDefault();
      event.stopPropagation();
      onToggle();
    } else if (event.key === "F2" && active) {
      event.preventDefault();
      event.stopPropagation();
      onRename();
    } else if ((event.key === "Delete" || (event.key === "Enter" && armed)) && active) {
      event.preventDefault();
      event.stopPropagation();
      onDelete();
    }
  };
  return (
    <Tooltip side="left" content={tip}>
      <button
        ref={buttonRef}
        type="button"
        data-palette-button=""
        data-arm-zone={active ? `palette:${active.id}` : undefined}
        aria-expanded={open}
        aria-controls={listId}
        aria-label={
          active ? `Palette, ${active.name}${active.cause ? `, ${active.cause}` : ""}` : "Palette, none chosen"
        }
        onKeyDown={onKeyDown}
        onClick={onToggle}
        className={`flex h-7 min-w-0 flex-1 items-center justify-between gap-1 rounded-[5px] border border-[var(--field-border)] bg-white px-2 text-sm ${RING} ${
          armed ? "ring-2 ring-[var(--destructive)]" : ""
        }`}
      >
        {active && isConflictCopy(active.name) ? (
          <Split {...SMALL_GLYPH} aria-hidden className="shrink-0" />
        ) : null}
        {active?.origin === "provided" ? <Lock {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
        {active?.origin === "project" ? <Paperclip {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
        <span
          ref={text}
          className={`min-w-0 flex-1 truncate text-left ${active ? "" : "text-[var(--field-placeholder)]"}`}
        >
          {active ? active.name : "No palette chosen"}
        </span>
        {open ? <ChevronUp size={16} aria-hidden /> : <ChevronDown size={16} aria-hidden />}
      </button>
    </Tooltip>
  );
}
