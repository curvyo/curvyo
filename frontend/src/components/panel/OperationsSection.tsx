import { ArrowDownToLine } from "lucide-react";
import { FamilyBodyView } from "@/components/panel/FamilyBody";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";

import { DropBadgePill } from "@/components/DropBadgePill";
import { OperationRowView, type RowActions } from "@/components/panel/OperationRow";
import { OperationBody } from "@/components/panel/OperationBody";
import { MaterialPick } from "@/components/panel/MaterialPick";
import { allPickValue } from "@/lib/operationSettingsRows";
import { OperationSettingsBlock } from "@/components/panel/OperationSettingsBlock";
import type { OperationsApi } from "@/hooks/useOperations";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import type { OperationSettingsApi } from "@/hooks/useOperationSettings";
import type { OperationToolsApi } from "@/hooks/useOperationTools";
import { NO_ROWS, extend, press as pressRow, prune, type PressMods, type RowSelection } from "@/lib/rowSelection";
import {
  firstAppended,
  ghostTop,
  insertionEdge,
  listEntries,
  nextFocusIndex,
  neighbourIndex,
  rowDigit,
  sectionOf,
  sectionRuns,
  itemsText,
  type ListEntry,
} from "@/lib/operationRows";
import { operationIdKey, type OperationsView } from "@/lib/operationsView";
import { bodyOpen, pressUnfolds, rowHeight, unfoldedViewport } from "@/lib/operationUnfold";
import { visibleRange } from "@/lib/operationWindow";
import { ToggleButton } from "@/components/ui/toggle-button";
import { PreviewToggle } from "@/components/cnc3d/PreviewToggle";
import { ToolChangeToggle } from "@/components/toolChange/ToolChangeToggle";
import { setCncPanelHighlight } from "@/lib/cncPanelStore";

/** The list's scroll area: 300 px high; the rows outside it (and the overscan) are not drawn. */
const VIEWPORT = 300;
const OVERSCAN = 120;

interface OperationsSectionProps {
  api: OperationsApi;
  /** Items selected on the canvas: the ticks show in the rows while it is above 0. */
  selectionCount: number;
  onReturnFocus: () => void;
  /** The Fixture jobs section (`specs/0103-fixture-jobs`), drawn under the list. */
  fixtureJobs?: ReactNode;
  /** The Print and cut group, between Fixture jobs and Output (`specs/0121` UX notes P9). */
  printAndCut?: ReactNode;
  /** The muted, unselectable row of a placed sheet's marks: "Registration marks (not cut)"
   * (`specs/0121` criterion 5). */
  notCut?: string | null;
  /** The output group (`specs/0029` UX 6.3), drawn after the Fixture jobs section. */
  outputGroup?: ReactNode;
  /** The Settings block's commands (`specs/0028-material-test-library`). */
  settings: OperationSettingsApi;
  /** The operation tools: the fold of a row, its options and the status of a kind press
   * (`specs/0111-laser-operation-tools`). */
  tools: OperationToolsApi;
  /** "Edit material" in the Settings block: opens the Materials tab on that material. */
  onEditMaterial: (id: string) => void;
}

/** The index of a key in the view's rows, `-1` for a row that is gone. */
/** Whether the row at `index` may move by `step` inside its section: the arrow is hidden where it
 * may not (ux-notes 4.6; a Cut never moves across the section line). */
function canMove(view: OperationsView, index: number, step: -1 | 1): boolean {
  const target = index + step;
  if (target < 0 || target >= view.rows.length) return false;
  if (!view.cutsLast) return true;
  return sectionOf(view.rows[target]) === sectionOf(view.rows[index]);
}

function indexOfKey(view: OperationsView, key: string): number {
  return view.rows.findIndex((row) => operationIdKey(row.id) === key);
}

/** The key of the row an entry list points at for each row index. */
function entryOfRow(entries: ListEntry[]): number[] {
  const map: number[] = [];
  entries.forEach((entry, at) => {
    if (entry.kind === "row") map[entry.index] = at;
  });
  return map;
}

/**
 * The Operations tab of a laser page (`specs/0101-laser-operations` `ux-notes.md`): the add group,
 * the Cuts last switch, the operation list in its sections (windowed), the clone member rows, the
 * View switch, the Fixture jobs section, the output group and the notice. Nothing here decides a rule;
 * the session does, and the view is re-read after each call.
 */
/** The names of the two section groups (`ux-notes.md` 4.3). */
const SECTION_NAMES = { marking: "Marking", cutting: "Cutting" } as const;

export function OperationsSection({ api, selectionCount, onReturnFocus, fixtureJobs, printAndCut, notCut, outputGroup, settings, tools, onEditMaterial }: OperationsSectionProps) {
  const { view, notice, dropKey, dropBadge } = api;
  /** A coarse pointer takes the 64 px rows (`specs/0029` P25). */
  const coarse = useMemo(() => window.matchMedia?.("(pointer: coarse)").matches ?? false, []);
  /** The selected rows (Ctrl and Shift extend, `specs/0028` ux-notes 8.2); one opens its Settings block. */
  const [selection, setSelection] = useState<RowSelection>(NO_ROWS);
  /** The row whose name is being edited in place (criterion 3): one at a time. */
  const [renamingKey, setRenamingKey] = useState<string | null>(null);
  /** The one armed trash of the tab (`0081`): a row's trash by its key. */
  const arm = useDeleteArm();
  /** A reorder drag (ux-notes 4.6): the source row, the start Y and the place it would land. */
  const [dropAt, setDropAt] = useState<number | null>(null);
  /** The row index of an active drag, shown without the drop ground (render-safe copy of `drag`). */
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  /** The ghost (ux-notes 4.6): the pointer's Y, the list's box and the picked row's name. */
  const [ghost, setGhost] = useState<{ y: number; offset: number; left: number; top: number; bottom: number; width: number; label: string } | null>(null);
  const drag = useRef<{ key: string; index: number; startY: number; offset: number; active: boolean } | null>(null);
  // The list changing under an armed trash disarms it (`0081`; ux-notes 4.5): a reorder, a row
  // added or removed, a Cuts last switch.
  const order = view ? view.rows.map((row) => operationIdKey(row.id)).join("|") + (view?.cutsLast ? "+" : "-") : "";
  const orderKeys = view ? view.rows.map((row) => operationIdKey(row.id)) : [];
  const selectedKeys = prune(selection, orderKeys).keys;
  const openKey = selectedKeys.length === 1 ? selectedKeys[0] : null;
  /** The one open body's measured height, with the row it was measured for (UX 6.1, 12). */
  const [measured, setMeasured] = useState<{ key: string; height: number } | null>(null);
  const bodyKey = view ? (view.rows.find((row) => bodyOpen(row, selectedKeys)) ?? null) : null;
  const openBodyKey = bodyKey ? operationIdKey(bodyKey.id) : null;
  const bodyHeight = measured !== null && measured.key === openBodyKey ? measured.height : null;
  const onBodyHeight = useCallback((key: string, height: number) => setMeasured({ key, height }), []);
  const disarmArm = arm.disarm;
  useEffect(() => {
    disarmArm();
  }, [disarmArm, order]);
  // The selected rows' moves are highlighted in the CNC 3D preview (`aavx` criterion 9).
  const selectedText = selectedKeys.join(",");
  useEffect(() => {
    setCncPanelHighlight(selectedText === "" ? [] : selectedText.split(","));
  }, [selectedText]);

  const [stop, setStop] = useState(0);
  const [scrollTop, setScrollTop] = useState(0);
  const listRef = useRef<HTMLDivElement>(null);
  /** The room between the list's top and the bottom of what scrolls it (`specs/0139` UX review). */
  const [room, setRoom] = useState<number | null>(null);
  useLayoutEffect(() => {
    const measure = () => {
      const next = roomUnder(listRef.current);
      setRoom((previous) => (previous === next ? previous : next));
    };
    measure();
    window.addEventListener("resize", measure);
    return () => window.removeEventListener("resize", measure);
  });
  const addRef = useRef<HTMLElement>(null);
  /** A row to focus after the next render: a moved row keeps the focus, a deleted one hands it on. */
  const pending = useRef<number | "add" | null>(null);

  useEffect(() => {
    const target = pending.current;
    pending.current = null;
    if (target === "add") {
      addRef.current?.querySelector<HTMLElement>("button")?.focus();
    } else if (typeof target === "number") {
      focusRow(listRef.current, target);
    }
  });

  // A kind button press in the Select bar selects the row it wrote to (not unfolded) and brings it
  // into view (`specs/0111` UX 3.3). A press from before this tab was drawn is not replayed.
  const pressedSeq = tools.pressed?.seq ?? 0;
  const pressedId = tools.pressed?.id ?? null;
  // A reveal from the Output tab's check is the one press that comes before the tab is drawn
  // and is replayed (`specs/0029` UX P15).
  const replayed = tools.pressed?.reveal ? pressedSeq - 1 : pressedSeq;
  const [seenPress, setSeenPress] = useState(replayed);
  if (pressedSeq > seenPress) {
    setSeenPress(pressedSeq);
    if (pressedId !== null) {
      const key = operationIdKey(pressedId);
      setSelection({ keys: [key], anchor: key });
      const index = view ? indexOfKey(view, key) : -1;
      if (index >= 0) setStop(index);
    }
  }
  const latest = useRef({ view, openBodyKey, bodyHeight });
  useEffect(() => {
    latest.current = { view, openBodyKey, bodyHeight };
  });
  const scrolledPress = useRef(replayed);
  useEffect(() => {
    if (pressedId === null || pressedSeq <= scrolledPress.current) return;
    scrolledPress.current = pressedSeq;
    const key = operationIdKey(pressedId);
    const { view: current, openBodyKey: openKeyNow, bodyHeight: height } = latest.current;
    const index = current ? indexOfKey(current, key) : -1;
    if (!current || index < 0) return;
    revealRow(listRef.current, listEntries(current, openKeyNow, height, coarse), index);
  }, [pressedSeq, pressedId, coarse]);

  // Rows appended after the existing ones (an embroidery import's Manual rows, `specs/0160` UX 25)
  // bring the first new row into view; nothing is selected and the focus stays where it is. A new
  // page's list (no row kept) does not scroll.
  const seenKeys = useRef<string[]>(orderKeys);
  useEffect(() => {
    const before = seenKeys.current;
    seenKeys.current = orderKeys;
    const first = firstAppended(before, orderKeys);
    const { view: current, openBodyKey: openKeyNow, bodyHeight: height } = latest.current;
    if (first === null || !current) return;
    revealRow(listRef.current, listEntries(current, openKeyNow, height, coarse), first);
    // `order` names the keys; `orderKeys` is a new array each render.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [order, coarse]);

  const dropAtRef = useRef<number | null>(null);
  useEffect(() => {
    dropAtRef.current = dropAt;
  });

  // The reorder drag (ux-notes 4.6): starts after 4 px, lands inside the section of the row, and is
  // one step on release. Escape cancels it; a release outside the section puts the row back.
  useEffect(() => {
    if (view === null) return;
    const bounds = (index: number) => {
      const section = sectionOf(view.rows[index]);
      let first = index;
      let last = index;
      while (view.cutsLast && first > 0 && sectionOf(view.rows[first - 1]) === section) first -= 1;
      while (view.cutsLast && last < view.rows.length - 1 && sectionOf(view.rows[last + 1]) === section) last += 1;
      return { first, last };
    };
    const landingAt = (clientY: number, source: number) => {
      const list = listRef.current;
      if (!list) return null;
      const rows = Array.from(list.querySelectorAll<HTMLElement>("li[data-row-index]"));
      // A drag down lands on the last row below the source whose midpoint the pointer passed; a drag
      // up lands on the first row above the source whose midpoint the pointer is above.
      let at = source;
      for (const element of rows) {
        const index = Number(element.dataset.rowIndex);
        const box = element.getBoundingClientRect();
        const middle = box.top + box.height / 2;
        if (index > source && clientY >= middle) at = index;
        if (index < source && clientY < middle) at = Math.min(at, index);
      }
      const { first, last } = bounds(source);
      return Math.min(last, Math.max(first, at));
    };
    const onMove = (event: PointerEvent) => {
      const current = drag.current;
      if (!current) return;
      if (!current.active) {
        if (Math.abs(event.clientY - current.startY) < 4) return;
        current.active = true;
        setDragFrom(current.index);
        // The list's box and the picked row's label are read here, in the handler, not in render.
        const box = listRef.current?.getBoundingClientRect();
        setGhost({
          y: event.clientY,
          offset: current.offset,
          left: box?.left ?? 0,
          top: box?.top ?? 0,
          bottom: box?.bottom ?? 0,
          width: box?.width ?? 0,
          label: view.rows[current.index]?.name ?? "",
        });
      }
      setGhost((previous) => (previous ? { ...previous, y: event.clientY } : previous));
      setDropAt(landingAt(event.clientY, current.index));
    };
    const finish = (apply: boolean) => {
      const current = drag.current;
      drag.current = null;
      setDropAt(null);
      setDragFrom(null);
      setGhost(null);
      if (!current || !current.active || !apply || view === null) return;
      const target = dropAtRef.current;
      if (target !== null && target !== current.index) {
        const row = view.rows[current.index];
        if (api.move(row.id, target)) {
          pending.current = target;
          setStop(target);
        }
      }
    };
    const onUp = () => finish(true);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && drag.current?.active) {
        event.preventDefault();
        event.stopPropagation();
        finish(false);
      }
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [view, api]);

  if (view === null) {
    return null;
  }

  const entries = listEntries(view, openBodyKey, bodyHeight, coarse);
  const rowEntry = entryOfRow(entries);
  const openIndex = openKey === null ? -1 : indexOfKey(view, openKey);
  // The unfolded row is one tall item: the list grows to hold it, up to the room left under its top
  // (the window's or its scroll container's), so the whole item part can be reached at any size.
  // Rounded up with 1 px to spare: fractional row heights summed below the content's own height
  // would show a horizontal scrollbar and clip the last row ("mm/min", UX review U4).
  const listHeight = Math.ceil(entries.reduce((sum, entry) => sum + entry.height, 0)) + 1;
  const viewport = openBodyKey === null ? VIEWPORT : unfoldedViewport(listHeight, room, VIEWPORT);
  const range = visibleRange(
    entries.map((entry) => entry.height),
    scrollTop,
    viewport,
    OVERSCAN,
    rowEntry[stop] ?? null,
    openIndex >= 0 ? (rowEntry[openIndex] ?? null) : null,
  );

  /** Brings row `index` into the window and focuses it once it is drawn. */
  const goToRow = (index: number) => {
    const list = listRef.current;
    const at = rowEntry[index];
    if (list && at !== undefined) {
      const top = entries.slice(0, at).reduce((sum, entry) => sum + entry.height, 0);
      if (top < list.scrollTop || top + entries[at].height > list.scrollTop + viewport) {
        list.scrollTop = Math.max(0, top - viewport / 2);
        setScrollTop(list.scrollTop);
      }
    }
    setStop(index);
    pending.current = index;
  };

  const actions: RowActions = {
    select: (row, rename = false, mods?: PressMods) => {
      const key = operationIdKey(row.id);
      // A press unfolds the row or folds it again; a rename (the second press of a double-click)
      // and a Ctrl or Shift press leave the fold alone (`specs/0111` UX 6.1).
      if (!rename && pressUnfolds(row, selectedKeys, mods ?? { ctrl: false, shift: false })) tools.unfold(row.id);
      setSelection((previous) => pressRow(prune(previous, orderKeys), orderKeys, key, mods ?? { ctrl: false, shift: false }));
      setStop(indexOfKey(view, key));
      if (rename) setRenamingKey(key);
    },
    rename: (row, name) => {
      api.rename(row.id, name);
    },
    endRename: (row, refocus) => {
      setRenamingKey(null);
      // Enter and Escape keep the focus on the row (ux-notes 4.4, 15): the row's name is focused once drawn.
      if (refocus) pending.current = indexOfKey(view, operationIdKey(row.id));
    },
    trash: (row) => {
      const key = operationIdKey(row.id);
      const label = `Press again to delete ${row.name}. Its ${itemsText(row.items)} become Not assigned.`;
      arm.press(`op:${key}`, label, () => {
        const index = indexOfKey(view, key);
        const left = view.rows.length - 1;
        if (api.remove(row.id)) {
          setSelection(NO_ROWS);
          pending.current = left === 0 ? "add" : Math.min(index, left - 1);
        }
        return `${row.name} deleted.`;
      });
    },
    setShow: (row, on) => {
      api.setShow(row.id, on);
    },
    setOutput: (row, on) => {
      api.setOutput(row.id, on);
    },
    tick: (row, on) => {
      api.tick(row.id, on);
    },
    step: (row, step) => {
      const index = indexOfKey(view, operationIdKey(row.id));
      const to = neighbourIndex(view, index, step);
      if (to !== null && api.move(row.id, to)) {
        pending.current = to;
        setStop(to);
      }
    },
    dragStart: (row, event: ReactPointerEvent<HTMLElement>) => {
      if (event.button !== 0 || view === null) return;
      const row_top = (event.currentTarget as HTMLElement).closest("li")?.getBoundingClientRect().top ?? event.clientY;
      drag.current = {
        key: operationIdKey(row.id),
        index: indexOfKey(view, operationIdKey(row.id)),
        startY: event.clientY,
        offset: event.clientY - row_top,
        active: false,
      };
    },
  };


  const onListKey = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    // The arrows inside a choice strip of an unfolded row (Dither) are the strip's, not the list's.
    if (event.altKey || (event.target as HTMLElement).closest("[role=radiogroup]")) return;
    const current = (event.target as HTMLElement).closest<HTMLElement>("li[data-row-index]");
    const index = current ? Number(current.dataset.rowIndex) : stop;
    const next = nextFocusIndex(view.rows.length, index, event.key);
    if (next !== null) {
      event.preventDefault();
      goToRow(next);
      // Shift+Up and Shift+Down extend the selection by one row (criterion 27).
      if (event.shiftKey && (event.key === "ArrowUp" || event.key === "ArrowDown") && current) {
        const focus = view.rows[index];
        if (focus) {
          setSelection(extend(prune(selection, orderKeys), orderKeys, operationIdKey(focus.id), event.key === "ArrowUp" ? -1 : 1));
        }
      }
    }
  };

  return (
    <section ref={addRef} aria-label="Operations" className="flex flex-col gap-2">
      {/* The top row: "Material for all" when shown, 4, the 3D preview toggle at the right
          (`specs/aavx-cnc-3d-preview-panel` UX §2). */}
      <div className="flex items-start gap-1 empty:hidden">
      {view.allMaterial === null ? null : (
        <div className="min-w-0 flex-1">
        <MaterialPick
          label="Material for all"
          name="Material for all operations"
          subject="all operations"
          value={allPickValue(view.allMaterial).text}
          mixed={view.allMaterial.mixed}
          currentId={view.allMaterial.id}
          entries={view.pick}
          disabledFor={(id) => (view.allMaterial?.disabled.find((entry) => entry.id === id)?.reason ?? null)}
          onPick={(id) => settings.pickAll(id)}
        />
        </div>
      )}
      <div className="ml-auto flex gap-1">
        <ToolChangeToggle />
        <PreviewToggle />
      </div>
      </div>
      {view.cutsLast === null ? null : (
        <ToggleButton icon={ArrowDownToLine}
          label="Cuts last"
          pressed={view.cutsLast}
          onPressedChange={(on) => api.setCutsLast(on)}
          onReturnFocus={onReturnFocus}
        />
      )}
      {view.rows.length === 0 ? (
        <p className="py-2 text-sm text-[var(--panel-muted-fg)]">No operations on this page.</p>
      ) : (
        <div
          ref={listRef}
          aria-label="Operations"
          role={view.cutsLast ? "group" : "list"}
          onKeyDown={onListKey}
          onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
          style={{ maxHeight: viewport }}
          className="flex flex-col overflow-y-auto overflow-x-hidden operations-list [scrollbar-width:thin]"
        >
          <div aria-hidden style={{ height: range.before }} />
          {sectionRuns(entries.slice(range.first, range.last), view.cutsLast === true).map((run, runIndex) => {
            const rows = run.entries.flatMap((entry) => (entry.kind === "row" ? [entry] : []));
            const header = run.entries.find((entry) => entry.kind === "header");
            const list = (
              <ul role="list" className="flex flex-col">
                {rows.map((entry) => (
                  <OperationRowView
                    key={operationIdKey(entry.row.id)}
                    row={entry.row}
                    index={entry.index}
                    digit={rowDigit(view, entry.index)}
                    total={view.rows.length}
                    height={entry.height}
                    base={rowHeight(entry.row, coarse)}
                    dropping={dropKey === operationIdKey(entry.row.id)}
                    dragSource={dragFrom === entry.index}
                    insertion={dragFrom !== null && dropAt === entry.index ? insertionEdge(dragFrom, dropAt) : null}
                    open={selectedKeys.includes(operationIdKey(entry.row.id))}
                    unfolded={openBodyKey === operationIdKey(entry.row.id)}
                    body={
                      openBodyKey === operationIdKey(entry.row.id) && entry.row.body !== null ? (
                        <FamilyBodyView
                          row={entry.row}
                          body={entry.row.body}
                          onEdit={(field, text) => api.editField(entry.row.id, field, text)}
                          output={
                            entry.row.body.family === "cnc"
                              ? { pick: (output) => settings.machineOutput(entry.row.id, output), level: (text) => settings.machineOutputLevel(entry.row.id, text) }
                              : undefined
                          }
                          hsv={api.hsv}
                          onReturnToRow={() => focusRow(listRef.current, entry.index, true)}
                          rowKey={operationIdKey(entry.row.id)}
                          onHeight={onBodyHeight}
                        />
                      ) : openBodyKey === operationIdKey(entry.row.id) ? (
                        <OperationBody
                          row={entry.row}
                          pick={view.pick}
                          settings={settings}
                          tools={tools}
                          onEditMaterial={onEditMaterial}
                          onReturnToRow={() => focusRow(listRef.current, entry.index, true)}
                          rowKey={operationIdKey(entry.row.id)}
                          onHeight={onBodyHeight}
                          tabChip={view.tabChip}
                        />
                      ) : undefined
                    }
                    renaming={renamingKey === operationIdKey(entry.row.id)}
                    armed={arm.armed === `op:${operationIdKey(entry.row.id)}`}
                    canUp={canMove(view, entry.index, -1)}
                    canDown={canMove(view, entry.index, 1)}
                    tabStop={entry.index === stop}
                    onFocusRow={() => setStop(entry.index)}
                    selecting={selectionCount > 0}
                    actions={actions}
                  />
                ))}
              </ul>
            );
            if (run.section === null) {
              return <div key={`flat-${runIndex}`}>{list}</div>;
            }
            // A section is a named group (`ux-notes.md` 4.3): its header is the group's name, drawn.
            return (
              <div key={`run-${run.section}-${runIndex}`} role="group" aria-label={SECTION_NAMES[run.section]} className="flex flex-col">
                {header?.kind === "header" && (
                  <div
                    aria-hidden
                    style={{ height: header.height }}
                    className="border-t border-[var(--divider,transparent)] pt-2 text-[11px] font-semibold text-[var(--panel-muted-fg)] first:border-t-0"
                  >
                    {SECTION_NAMES[run.section]}
                  </div>
                )}
                {list}
              </div>
            );
          })}
          <div aria-hidden style={{ height: range.after }} />
        </div>
      )}
      {/* One selected row shows its Settings in its unfolded body; several selected rows show
          the Material pick alone, under the list (`0028` M10). */}
      {selectedKeys.length > 1 ? (
        <OperationSettingsBlock
          key={selectedKeys.join("|")}
          rows={view.rows.filter((row) => selectedKeys.includes(operationIdKey(row.id)))}
          pick={view.pick}
          api={settings}
          onEditMaterial={onEditMaterial}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
      {notCut ? (
        <p aria-disabled className="px-1 text-xs text-[var(--panel-muted-fg)]">
          {notCut}
        </p>
      ) : null}
      {fixtureJobs}
      {printAndCut}
      {outputGroup}
      {notice && notice !== settings.skip ? (
        <p role="status" className="text-xs text-[var(--toolbar-icon)]">
          {notice}
        </p>
      ) : null}
      {dropBadge && <DropBadgePill badge={dropBadge} position="fixed" />}
      {ghost && (
        <div
          aria-hidden
          data-reorder-ghost=""
          className="pointer-events-none fixed z-50 flex h-10 items-center rounded-[8px] bg-[var(--value-fill)] px-2 text-sm text-[var(--toolbar-icon)] shadow"
          style={{
            left: ghost.left,
            top: ghostTop(ghost.y, ghost.offset, ghost.top, ghost.bottom, 40),
            width: ghost.width,
            opacity: 0.6,
          }}
        >
          {ghost.label}
        </div>
      )}
      <div role="status" aria-atomic="true" className="sr-only">
        {arm.status}
      </div>
      {/* "Cut 3 added." after a kind press: polite, nothing visible (`specs/0111` UX 10). */}
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {tools.status}
      </div>
    </section>
  );
}

/** Moves the focus to the name button of the row at `index`. */
/** Focuses row `index`'s name; `keepScroll` for a press in its body, which must not scroll the
 * list back to the row (`specs/0139` UX review). */
function focusRow(list: HTMLElement | null, index: number, keepScroll = false) {
  list?.querySelector<HTMLButtonElement>(`li[data-row-index="${index}"] [data-row-name]`)?.focus({ preventScroll: keepScroll });
}

/** The px the list may take: inside a scrolling ancestor (the panel) its visible height, which
 * the panel's own scroll brings fully into view; else what is left between the list's top and the
 * bottom of its clipping ancestor or the window. Less a small margin; `null` before it is drawn. */
function roomUnder(list: HTMLElement | null): number | null {
  if (!list) return null;
  let bottom = window.innerHeight;
  for (let at = list.parentElement; at; at = at.parentElement) {
    const overflow = getComputedStyle(at).overflowY;
    if (overflow === "auto" || overflow === "scroll") return Math.max(0, at.clientHeight - 8);
    if (overflow === "hidden") {
      bottom = Math.min(bottom, at.getBoundingClientRect().bottom);
      break;
    }
  }
  return Math.max(0, Math.floor(bottom - list.getBoundingClientRect().top - 8));
}

/** Scrolls `list` so the row `index` is in view (centred) when it is not. */
function revealRow(list: HTMLDivElement | null, entries: ListEntry[], index: number) {
  const at = entryOfRow(entries)[index];
  if (!list || at === undefined) return;
  const top = entries.slice(0, at).reduce((sum, entry) => sum + entry.height, 0);
  if (top < list.scrollTop || top + entries[at].height > list.scrollTop + VIEWPORT) {
    // The list's scroll event follows and keeps the window in step.
    list.scrollTop = Math.max(0, top - VIEWPORT / 2);
  }
}
