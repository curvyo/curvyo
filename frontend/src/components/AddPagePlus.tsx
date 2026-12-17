import { Plus } from "lucide-react";
import { createElement, type KeyboardEvent, useEffect, useReducer, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { storeKind } from "@/components/panel/AddPageGroup";
import {
  type AddPageSlot,
  type AddRow,
  boxHeight,
  buildRows,
  decodeRow,
  encodeRow,
  listRoom,
  listTarget,
  plusGlyph,
  plusLayout,
  rememberedRow,
  rowPx,
} from "@/lib/addPagePlus";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import { glyphOf } from "@/workbenches/iconNames";
import type { PageKindEntry } from "@/workbenches/registry";

/** What the plus needs of the Add page panel: the same kinds and machine lists its group uses. */
export interface AddPageSource {
  kinds: PageKindEntry[];
  profilesOf: (kind: string) => MachineProfileRow[];
  /** Adds a page of `kind` with the machine `profile` (empty for none). */
  onAdd: (kind: string, profile: string) => void;
  /** Shows the slot whole (`show_add_page_slot`): the room in px the box needs on screen. */
  onShowSlot: (room: { width: number; height: number }) => void;
}

const NAME = "Add page";
/** The last row pressed, per user on this computer (criterion 32); the panel reads `curvyo.addPage.kind`. */
const ROW_KEY = "curvyo.addPage.row";
const HOVER = "hover:bg-[color-mix(in_srgb,var(--toolbar-icon)_12%,var(--toolbar-bg))]";
const ROW =
  "flex w-full shrink-0 cursor-pointer items-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]";

function storedRow() {
  try {
    return decodeRow(window.localStorage.getItem(ROW_KEY));
  } catch {
    return null;
  }
}

function storeRow(row: AddRow) {
  try {
    window.localStorage.setItem(ROW_KEY, encodeRow({ kind: row.kind.id, profile: row.machine?.id ?? "" }));
  } catch {
    // Unreadable storage: the next box marks Drawing.
  }
  storeKind(row.kind.id);
}

/**
 * The Add page box at the next page's place (`specs/7v46-add-page-plus`, UX notes §2 and §3):
 * screen-sized chrome, no popup. One box holds the plus and a flat list of Drawing, Sketch and a
 * row per configured machine; one press on a row adds that page at once, a press on the plus adds
 * the remembered row. Not drawn when the slot is out of view or too small (`plusLayout`); the box
 * hides whole when the slot is smaller than it, and the plus stands alone and fits the view.
 */
export function AddPagePlus({
  slot,
  view,
  before,
  source,
}: {
  slot: AddPageSlot | null;
  view: { width: number; height: number };
  /** The right edge of the page the slot follows (`edgeBefore`), in screen px. */
  before: number;
  source: AddPageSource;
}) {
  const [, reread] = useReducer((n: number) => n + 1, 0);
  const [stop, setStop] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const coarse = typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true;
  const rows = buildRows(source.kinds, source.profilesOf);
  const layout = plusLayout(slot, coarse, view, before, rows.length);
  const marked = rememberedRow(rows, storedRow());
  const showing = layout?.box != null;
  // The marked row is in view when the box appears, also when it is row 11 or later.
  useEffect(() => {
    if (showing) list.current?.querySelector<HTMLElement>('[aria-current="true"]')?.scrollIntoView({ block: "nearest" });
  }, [showing, marked?.key]);
  if (layout === null) return null;
  const add = (row: AddRow) => {
    storeRow(row);
    reread();
    source.onAdd(row.kind.id, row.machine?.id ?? "");
  };
  const press = () => {
    if (layout.box !== null && marked) add(marked);
    else source.onShowSlot(listRoom(rows.length, coarse));
  };
  const stops = () => [...(list.current?.querySelectorAll<HTMLElement>("[data-list-stop]") ?? [])];
  const onKey = (event: KeyboardEvent<HTMLDivElement>) => {
    // Canvas shortcuts never run while focus is in the list; Escape is consumed there.
    event.stopPropagation();
    const target = event.target as HTMLElement;
    if (target.dataset.listStop === undefined) return;
    if (event.key === "Escape") {
      event.preventDefault();
      return;
    }
    if ((event.key === "Enter" || event.key === " ") && event.repeat) {
      event.preventDefault();
      return;
    }
    const all = stops();
    const to = listTarget(event.key, all.indexOf(target), all.length);
    if (to === null) return;
    event.preventDefault();
    all[to]?.focus();
    all[to]?.scrollIntoView({ block: "nearest" });
  };
  // One roving Tab stop: the last focused row, entering on the marked one.
  const rove = stop !== null && rows.some((r) => r.key === stop) ? stop : (marked?.key ?? null);
  const glyph = plusGlyph(layout.plus.size);
  const inBox = layout.box !== null;
  const plusButton = (
    <Tooltip side="bottom" content={NAME}>
      <button
        type="button"
        data-add-page-plus=""
        aria-label={NAME}
        // A press on the plus never reaches the canvas tools (criterion 5).
        onPointerDown={(event) => event.stopPropagation()}
        onContextMenu={(event) => event.preventDefault()}
        onClick={press}
        className={`pointer-events-auto flex shrink-0 cursor-pointer items-center justify-center text-[var(--toolbar-icon)] outline-none ${HOVER} ${
          inBox
            ? "w-full rounded-[5px] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
            : "absolute rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--toolbar-bg)] focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-[var(--editor-accent)]"
        }`}
        style={
          inBox
            ? { height: layout.plus.height }
            : { left: layout.plus.left, top: layout.plus.top, width: layout.plus.width, height: layout.plus.height }
        }
      >
        <Plus size={glyph.size} strokeWidth={glyph.stroke} absoluteStrokeWidth aria-hidden />
      </button>
    </Tooltip>
  );
  if (layout.box === null) return plusButton;
  return (
    <div
      role="group"
      aria-label={NAME}
      data-add-page-box=""
      className="pointer-events-auto absolute flex flex-col rounded-[8px] bg-[var(--toolbar-bg)] p-2 text-[var(--toolbar-icon)] shadow-[var(--panel-elevation-shadow)]"
      style={{ left: layout.box.left, top: layout.box.top, width: layout.box.width, height: boxHeight(rows.length, coarse) }}
      onPointerDown={(event) => event.stopPropagation()}
      onContextMenu={(event) => event.preventDefault()}
    >
      {plusButton}
      <div
        ref={list}
        data-add-page-list=""
        className="mt-[6px] flex flex-col overflow-y-auto overscroll-contain [scrollbar-width:thin]"
        style={{ maxHeight: 10 * rowPx(coarse) }}
        onKeyDown={onKey}
      >
        {rows.map((row) => (
          <button
            key={row.key}
            type="button"
            data-list-stop=""
            data-kind={row.kind.id}
            data-machine={row.machine?.id}
            aria-label={row.machine ? `Add ${row.kind.label} page, machine ${row.machine.name}` : `Add ${row.kind.label} page`}
            aria-current={row === marked ? "true" : undefined}
            tabIndex={rove === row.key ? 0 : -1}
            onFocus={() => setStop(row.key)}
            onClick={() => add(row)}
            className={`${ROW} gap-2 px-2 text-sm ${row === marked ? "bg-[var(--value-fill)] shadow-[inset_3px_0_0_var(--editor-accent)]" : HOVER}`}
            style={{ height: rowPx(coarse) }}
          >
            {createElement(glyphOf(row.kind.icon), { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true, "aria-hidden": true, className: "shrink-0" })}
            <span className="min-w-0 truncate">{row.text}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
