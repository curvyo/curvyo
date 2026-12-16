import { ChevronDown, ChevronRight, Image, TriangleAlert } from "lucide-react";
import { useContext, useEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { AdjustmentsGroup } from "@/components/panel/AdjustmentsGroup";
import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { PicturesContext } from "@/lib/picturesContext";
import type { OperationRow } from "@/lib/operationsView";
import { focusAfterLeave, pictureRowKey, pictureStop, type PictureRow, type PicturesPart as Part } from "@/lib/picturesView";

const RULE = { background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" };

/** One picture row, 40 px (`specs/cb8k` `ux-notes.md` §8.1): chevron, Image glyph, the name;
 * line 2 the summary. */
function PictureRowButton({
  row,
  index,
  tabStop,
  onPress,
  onKey,
  onFocus,
}: {
  row: PictureRow;
  index: number;
  tabStop: boolean;
  onPress: () => void;
  onKey: (event: KeyboardEvent<HTMLButtonElement>) => void;
  onFocus: () => void;
}) {
  const Chevron = row.open ? ChevronDown : ChevronRight;
  return (
    <button
      type="button"
      data-picture-row={index}
      tabIndex={tabStop ? 0 : -1}
      aria-expanded={row.readable ? row.open : undefined}
      aria-label={`${row.name}, ${row.summary}`}
      onClick={onPress}
      onKeyDown={onKey}
      onFocus={onFocus}
      className="flex h-10 w-full flex-col justify-center rounded-[5px] px-1 text-left outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
    >
      <span className="flex h-5 items-center gap-1 text-[var(--toolbar-icon)]">
        {row.readable ? <Chevron {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : <span aria-hidden className="w-3 shrink-0" />}
        <Image {...GLYPH} aria-hidden className="shrink-0" />
        <span className={`min-w-0 flex-1 truncate text-sm ${row.open ? "font-semibold" : ""}`}>{row.name}</span>
      </span>
      <Tooltip side="left" content={row.summary}>
        <span className="flex h-4 min-w-0 items-center gap-1 pl-4 text-xs text-[var(--panel-muted-fg)]">
          {row.stale || !row.readable ? <TriangleAlert {...SMALL_GLYPH} aria-hidden className="shrink-0" /> : null}
          <span className="min-w-0 truncate">{row.summary}</span>
        </span>
      </Tooltip>
    </button>
  );
}

/**
 * The Pictures part of an unfolded Image row (`specs/cb8k-image-sharpen` criteria 31 to 38,
 * `ux-notes.md` §8): a hairline, the sub-heading, the list of pictures as one Tab stop with the
 * open picture's Adjustments group under its row, and the document's Stored results line last.
 * It spans the content column (the body's left indent cancelled; it ends at the row's right
 * padding, customer review of slice 6). Opening a row selects the picture
 * in the session, which decides which row is open.
 */
export function PicturesPart({ row, part, onReturnToRow }: { row: OperationRow; part: Part; onReturnToRow: () => void }) {
  const host = useContext(PicturesContext);
  const list = useRef<HTMLUListElement>(null);
  const [focused, setFocused] = useState<number | null>(null);
  const stop = focused ?? pictureStop(part.rows);
  const count = useRef(part.rows.length);
  // The focused row's picture left the operation: the next row, else the previous, else the
  // operation row (criterion 38).
  useEffect(() => {
    const before = count.current;
    count.current = part.rows.length;
    if (focused === null || part.rows.length >= before) return;
    if (!list.current?.contains(document.activeElement) && document.activeElement !== document.body) return;
    const next = focusAfterLeave(focused, part.rows.length);
    if (next === null) onReturnToRow();
    else list.current?.querySelector<HTMLElement>(`[data-picture-row="${next}"]`)?.focus();
  }, [part.rows.length, focused, onReturnToRow]);
  if (host === null) return null;
  const { adjust } = host;
  const focusRow = (index: number) => list.current?.querySelector<HTMLElement>(`[data-picture-row="${index}"]`)?.focus();
  const press = (index: number, open: boolean) => {
    if (adjust.setPictureRowOpen(row.id, index, open)) setFocused(index);
  };
  const onKey = (index: number) => (event: KeyboardEvent<HTMLButtonElement>) => {
    const action = pictureRowKey(event.key, index, part.rows.length);
    if (action === null) return;
    event.preventDefault();
    event.stopPropagation();
    if (action.kind === "move") {
      setFocused(action.to);
      focusRow(action.to);
    } else if (action.kind === "open") {
      if (!part.rows[index]?.open) press(index, true);
    } else if (action.kind === "fold") {
      if (part.rows[index]?.open) press(index, false);
    } else {
      onReturnToRow();
    }
  };
  return (
    <div data-pictures-part="" className="-ml-4 -mr-1 flex min-w-0 flex-col gap-0.5 px-1">
      <div aria-hidden className="my-1 h-px" style={RULE} />
      <h4 className="flex h-5 items-center gap-1 text-xs font-semibold text-[var(--toolbar-icon)]">
        <Image size={14} strokeWidth={1.5} aria-hidden />
        Pictures
      </h4>
      <ul ref={list} role="list" aria-label={part.name} className="flex flex-col">
        {part.rows.map((picture, index) => (
            <li key={index} className="flex flex-col">
              <PictureRowButton
                row={picture}
                index={index}
                tabStop={index === Math.min(stop, part.rows.length - 1)}
                onPress={() => press(index, !picture.open)}
                onKey={onKey(index)}
                onFocus={() => setFocused(index)}
              />
              {picture.open && adjust.view ? (
                <div data-picture-block="" className="min-w-0 pb-1 pt-0.5">
                  <AdjustmentsGroup
                    adjust={adjust}
                    view={adjust.view}
                    name={picture.name}
                    onToggleBeforeAfter={host.onToggleBeforeAfter}
                    onReturnFocus={host.onReturnFocus}
                    onEscape={() => focusRow(index)}
                  />
                </div>
              ) : null}
            </li>
        ))}
      </ul>
      {part.storedResults !== null ? (
        <>
          <div aria-hidden className="my-1 h-px" style={RULE} />
          <p
            data-stored-results=""
            className={`flex h-4 items-center gap-1 text-xs ${part.storedResults.warns ? "text-[var(--toolbar-icon)]" : "text-[var(--panel-muted-fg)]"}`}
          >
            {part.storedResults.warns ? <TriangleAlert {...SMALL_GLYPH} aria-hidden /> : null}
            {part.storedResults.line}
          </p>
        </>
      ) : null}
    </div>
  );
}
