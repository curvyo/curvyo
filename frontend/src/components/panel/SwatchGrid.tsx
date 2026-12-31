import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent as ReactPointerEvent } from "react";

import { TooltipText } from "@/components/panel/TooltipText";
import { Tooltip } from "@/components/ui/tooltip";
import { type LabelledEntry, entryLabel, entryTooltipLines } from "@/lib/colourBlocksView";
import {
  CELL,
  GRID_COLUMNS,
  GRID_LEFT,
  altMoveTarget,
  clampPosition,
  dropTarget,
  gridTarget,
  insertionAt,
} from "@/lib/swatchGridNav";

/** A cell: `#RRGGBBAA`, its name and, in a palette, its thread. */
export type GridEntry = LabelledEntry;

interface SwatchGridProps {
  /** The grid's accessible name: "Color history" or "Colors of Workshop". */
  label: string;
  entries: GridEntry[];
  /** Rows the viewport shows: it is `rows` x 24 high and scrolls when the palette has more
   * (`specs/0022-color-management` criterion 51, UX notes U23). */
  rows: number;
  /** A click or Enter on an entry (pointer apply also returns the focus, `fromPointer`). */
  onApply: (index: number, fromPointer: boolean) => void;
  /** A user palette: Alt+arrows, drag, Delete and the current cell. */
  editable?: boolean;
  /** The current cell of a user palette (the entry Remove acts on). */
  current?: number | null;
  onCurrent?: (index: number) => void;
  /** One drop or one Alt+arrow: entry `from` ends at `to`. */
  onMove?: (from: number, to: number) => void;
  /** The first Delete arms, the second removes (the caller's armed press). */
  onDeleteKey?: (index: number) => void;
  /** The target id an entry arms (`entry:<palette>:<index>`), or `null` for none. */
  armTarget?: (index: number) => string | null;
  /** The entry that is armed, if any (Enter removes it instead of applying). */
  armedIndex?: number | null;
  /** A move said aloud (the status region). */
  onAnnounce?: (text: string) => void;
  /** A press on a cell hands the focus back to the canvas. */
  onReturnFocus: () => void;
  /** Where the roving position goes after a change the grid did not make (a history apply). */
  followHex?: string | null;
  /** F2 on a cell: Rename color (a user palette). */
  onRenameKey?: (index: number) => void;
  /** Scrolls the entry into view when `nonce` changes (an added or picked entry). */
  reveal?: { index: number; nonce: number } | null;
}

/** One 20 px swatch: the colour at its alpha over a 5 px checkerboard. */
function CellFace({ hex }: { hex: string }) {
  const alpha = Number.parseInt(hex.slice(7, 9), 16) / 255;
  return (
    <span
      aria-hidden
      className="relative block size-5 overflow-hidden rounded-[3px] border border-[var(--swatch-border)]"
      style={{
        backgroundImage:
          "repeating-conic-gradient(var(--checker-b) 0% 25%, var(--checker-a) 0% 50%)",
        backgroundSize: "10px 10px",
      }}
    >
      <span
        className="absolute inset-0"
        style={{ background: `rgb(${Number.parseInt(hex.slice(1, 3), 16)} ${Number.parseInt(hex.slice(3, 5), 16)} ${Number.parseInt(hex.slice(5, 7), 16)} / ${alpha})` }}
      />
    </span>
  );
}

interface Drag {
  from: number;
  /** Pointer position in the grid's coordinates. */
  x: number;
  y: number;
  insertion: number | null;
}

/**
 * The swatch grid of History and Palette (`specs/0022-color-management` criteria 9, 10, 14, 18, UX
 * notes U4, U9): 10 cells per row, 24 px hit areas with a 20 px swatch, one Tab stop with a roving
 * position and arrow keys in two dimensions. A user palette also reorders by pointer drag and by
 * Alt+arrows.
 */
export function SwatchGrid({
  label,
  entries,
  rows,
  onApply,
  editable = false,
  current = null,
  onCurrent,
  onMove,
  onDeleteKey,
  armTarget,
  armedIndex = null,
  onAnnounce,
  onReturnFocus,
  followHex = null,
  onRenameKey,
  reveal = null,
}: SwatchGridProps) {
  const box = useRef<HTMLDivElement>(null);
  const viewport = useRef<HTMLDivElement>(null);
  const lastPointer = useRef<{ x: number; y: number } | null>(null);
  const cells = useRef<(HTMLDivElement | null)[]>([]);
  const [roving, setRoving] = useState(0);
  const [drag, setDrag] = useState<Drag | null>(null);
  const press = useRef<{ index: number; x: number; y: number; timer: number | null; id: number } | null>(null);
  const count = entries.length;
  const contentRows = Math.max(1, Math.ceil(count / GRID_COLUMNS));
  const scrolls = contentRows > rows;
  const position = clampPosition(roving, count);

  // The roving position follows its entry when the list changed (an apply moved it to the front).
  const followed = useRef<string | null>(null);
  useEffect(() => {
    if (followHex !== null && followHex !== followed.current) {
      const at = entries.findIndex((entry) => entry.hex === followHex);
      if (at >= 0) {
        setRoving(at);
        // Keyboard focus follows the entry to its new place.
        if (box.current?.contains(document.activeElement)) {
          window.requestAnimationFrame(() => cells.current[at]?.focus());
        }
      }
    }
    followed.current = followHex;
  }, [followHex, entries]);

  const focusCell = (index: number) => {
    setRoving(index);
    window.requestAnimationFrame(() => {
      cells.current[index]?.focus();
      cells.current[index]?.scrollIntoView({ block: "nearest" });
    });
  };

  // An added or picked entry is brought into view.
  const revealed = useRef<number | null>(null);
  useEffect(() => {
    if (reveal && reveal.nonce !== revealed.current) {
      cells.current[reveal.index]?.scrollIntoView({ block: "nearest" });
      setRoving(reveal.index);
    }
    revealed.current = reveal?.nonce ?? null;
  }, [reveal]);

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>, index: number) => {
    if (event.altKey && editable) {
      const to = altMoveTarget(event.key, index, count);
      if (to !== null) {
        // Alt+Left and Alt+Right are browser Back and Forward on Windows and Linux.
        event.preventDefault();
        event.stopPropagation();
        if (to !== index) {
          onMove?.(index, to);
          focusCell(to);
          onCurrent?.(to);
          onAnnounce?.(`Moved ${entries[index].hex} to place ${to + 1} of ${count}.`);
        }
        return;
      }
    }
    if (event.altKey || event.ctrlKey || event.metaKey) {
      return;
    }
    const target = gridTarget(event.key, index, count);
    if (target !== null) {
      event.preventDefault();
      event.stopPropagation();
      focusCell(target);
      if (editable) {
        onCurrent?.(target);
      }
      return;
    }
    if (event.key === "F2" && editable) {
      event.preventDefault();
      event.stopPropagation();
      onRenameKey?.(index);
      return;
    }
    if (event.key === "Delete" && editable) {
      event.preventDefault();
      event.stopPropagation();
      onDeleteKey?.(index);
      return;
    }
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      event.stopPropagation();
      if (editable && armedIndex === index && event.key === "Enter") {
        onDeleteKey?.(index);
        return;
      }
      onApply(index, false);
      if (editable) {
        onCurrent?.(index);
      }
    }
  };

  const local = (clientX: number, clientY: number) => {
    const rect = box.current?.getBoundingClientRect();
    return { x: clientX - (rect?.left ?? 0), y: clientY - (rect?.top ?? 0) };
  };

  const endPress = () => {
    if (press.current?.timer) {
      window.clearTimeout(press.current.timer);
    }
    press.current = null;
  };

  /** The boundary under the pointer; none more than 12 px outside the viewport (UX notes U9). */
  const insertionFor = (clientX: number, clientY: number): number | null => {
    const view = viewport.current?.getBoundingClientRect();
    if (
      view &&
      (clientX < view.left - 12 || clientX > view.right + 12 || clientY < view.top - 12 || clientY > view.bottom + 12)
    ) {
      return null;
    }
    const at = local(clientX, clientY);
    return insertionAt(at.x, Math.min(Math.max(at.y, 0), contentRows * CELL - 1), count, contentRows);
  };

  const startDrag = (from: number, clientX: number, clientY: number) => {
    const at = local(clientX, clientY);
    lastPointer.current = { x: clientX, y: clientY };
    setDrag({ from, ...at, insertion: insertionFor(clientX, clientY) });
    onCurrent?.(from);
  };

  const onPointerDown = (event: ReactPointerEvent<HTMLDivElement>, index: number) => {
    if (event.button !== 0) {
      return;
    }
    press.current = { index, x: event.clientX, y: event.clientY, timer: null, id: event.pointerId };
    if (editable && event.pointerType === "touch") {
      // A coarse pointer starts a drag after a 400 ms hold.
      press.current.timer = window.setTimeout(() => {
        if (press.current) {
          startDrag(press.current.index, press.current.x, press.current.y);
        }
      }, 400);
    }
  };

  // The drag and the click both finish on the window, so a release outside the cell still ends.
  useEffect(() => {
    const move = (event: PointerEvent) => {
      const held = press.current;
      if (!held) {
        return;
      }
      if (drag === null) {
        // oxlint-disable-next-line no-restricted-properties -- a pointer distance against a pixel threshold, nothing is stored
        const far = Math.hypot(event.clientX - held.x, event.clientY - held.y) > 4;
        if (far && editable && event.pointerType !== "touch") {
          startDrag(held.index, event.clientX, event.clientY);
        }
        return;
      }
      const at = local(event.clientX, event.clientY);
      lastPointer.current = { x: event.clientX, y: event.clientY };
      setDrag({ ...drag, ...at, insertion: insertionFor(event.clientX, event.clientY) });
    };
    const up = (event: PointerEvent) => {
      const held = press.current;
      if (!held || event.pointerId !== held.id) {
        return;
      }
      if (drag !== null) {
        const to = drag.insertion === null ? null : dropTarget(drag.from, drag.insertion);
        setDrag(null);
        if (to !== null) {
          onMove?.(drag.from, to);
          setRoving(to);
          onCurrent?.(to);
          onAnnounce?.(`Moved ${entries[drag.from].hex} to place ${to + 1} of ${count}.`);
        }
      } else if (event.target instanceof Element && cells.current[held.index]?.contains(event.target)) {
        setRoving(held.index);
        onApply(held.index, true);
        if (editable) {
          onCurrent?.(held.index);
        }
        onReturnFocus();
      }
      endPress();
    };
    const key = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape" && drag !== null) {
        event.preventDefault();
        event.stopPropagation();
        setDrag(null);
        endPress();
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("keydown", key, true);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("keydown", key, true);
    };
    // The handlers read the current drag and entries, so they follow every change of them.
  });

  // Over a long palette the grid scrolls one row per 120 ms while the pointer is in the top or bottom
  // 12 px of the viewport or up to 12 px outside it, and the insertion line follows.
  const dragging = drag !== null;
  useEffect(() => {
    if (!dragging) {
      return undefined;
    }
    const timer = window.setInterval(() => {
      const pointer = lastPointer.current;
      const element = viewport.current;
      if (!pointer || !element) {
        return;
      }
      const view = element.getBoundingClientRect();
      if (pointer.y < view.top + 12 && pointer.y >= view.top - 12) {
        element.scrollTop -= CELL;
      } else if (pointer.y > view.bottom - 12 && pointer.y <= view.bottom + 12) {
        element.scrollTop += CELL;
      } else {
        return;
      }
      const at = local(pointer.x, pointer.y);
      setDrag((held) => (held ? { ...held, ...at, insertion: insertionFor(pointer.x, pointer.y) } : held));
    }, 120);
    return () => window.clearInterval(timer);
    // Reads the current entries through the render it was made in.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [dragging, count]);

  // The insertion mark sits on the boundary the drop would use; none at the dragged entry's own
  // two boundaries or outside the grid.
  const dropOk =
    drag !== null && drag.insertion !== null && dropTarget(drag.from, drag.insertion) !== null;
  const markAt = (() => {
    if (!dropOk || drag === null || drag.insertion === null) {
      return null;
    }
    // "At the end" is the end of the last row, also when that row is full.
    const atEnd = drag.insertion >= count;
    const row = Math.floor((atEnd ? count - 1 : drag.insertion) / GRID_COLUMNS);
    const column = atEnd ? ((count - 1) % GRID_COLUMNS) + 1 : drag.insertion % GRID_COLUMNS;
    return { left: GRID_LEFT + column * CELL - 1, top: row * CELL };
  })();

  const rowsOf: number[][] = [];
  for (let start = 0; start < count; start += GRID_COLUMNS) {
    rowsOf.push(Array.from({ length: Math.min(GRID_COLUMNS, count - start) }, (_, k) => start + k));
  }
  const showCurrentRing = (index: number) => editable && current === index;

  return (
    <div
      ref={viewport}
      className="overflow-y-auto"
      // The thin scrollbar sits in the panel's right padding, so the grid keeps its place.
      style={{
        width: scrolls ? 256 : 244,
        marginRight: scrolls ? -12 : 0,
        height: rows * CELL,
        scrollSnapType: scrolls ? "y mandatory" : undefined,
        overscrollBehavior: scrolls ? "contain" : undefined,
        scrollbarWidth: "thin",
      }}
    >
    <div
      ref={box}
      role="grid"
      aria-label={label}
      aria-colcount={GRID_COLUMNS}
      aria-rowcount={rowsOf.length}
      className="relative select-none"
      style={{ width: 244, height: contentRows * CELL, cursor: drag !== null ? (drag.insertion === null ? "not-allowed" : "grabbing") : undefined }}
    >
      {rowsOf.map((indices, rowNumber) => (
        <div key={rowNumber} role="row" className="flex" style={{ height: CELL, marginLeft: GRID_LEFT, scrollSnapAlign: "start" }}>
          {indices.map((index) => {
            const entry = entries[index];
            const accessible = entryLabel(entry);
            return (
              <Tooltip key={index} side="left" content={<TooltipText lines={entryTooltipLines(entry)} />}>
                <div
                  ref={(element) => {
                    cells.current[index] = element;
                  }}
                  role="gridcell"
                  tabIndex={index === position ? 0 : -1}
                  aria-label={accessible}
                  aria-selected={editable ? current === index : undefined}
                  aria-keyshortcuts={editable ? "Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown Delete" : undefined}
                  data-arm-zone={armTarget?.(index) ?? undefined}
                  data-swatch-cell=""
                  onKeyDown={(event) => onKeyDown(event, index)}
                  onFocus={() => {
                    setRoving(index);
                    if (editable) {
                      onCurrent?.(index);
                    }
                  }}
                  onPointerDown={(event) => onPointerDown(event, index)}
                  className={`flex items-center justify-center rounded-[3px] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] ${
                    showCurrentRing(index) ? "ring-2 ring-inset ring-[var(--toolbar-icon)] focus-visible:ring-[var(--editor-accent)]" : ""
                  }`}
                  style={{ width: CELL, height: CELL, touchAction: "none" }}
                >
                  <CellFace hex={entry.hex} />
                </div>
              </Tooltip>
            );
          })}
        </div>
      ))}
      {markAt ? (
        <span
          aria-hidden
          className="pointer-events-none absolute w-0.5 bg-[var(--editor-accent)]"
          style={{ left: markAt.left, top: markAt.top, height: CELL }}
        />
      ) : null}
      {drag !== null ? (
        <span
          aria-hidden
          className="pointer-events-none absolute opacity-70"
          style={{ left: drag.x - 10, top: drag.y - 10 }}
        >
          <CellFace hex={entries[drag.from].hex} />
        </span>
      ) : null}
    </div>
    </div>
  );
}
