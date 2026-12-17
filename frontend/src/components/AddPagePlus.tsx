import { ChevronDown, ChevronUp, Plus } from "lucide-react";
import { createElement, type KeyboardEvent, useReducer, useRef, useState } from "react";

import { InlinePickList, type PickRow } from "@/components/InlinePickList";
import { Tooltip } from "@/components/ui/tooltip";
import {
  type AddPageSlot,
  firstKind,
  hasMachine,
  listRoom,
  listTarget,
  machineOfKind,
  plusGlyph,
  plusLayout,
  workArea,
} from "@/lib/addPagePlus";
import { storeKind, storedKind, storeMachine, storedMachine } from "@/components/panel/AddPageGroup";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import { glyphOf } from "@/workbenches/iconNames";
import type { PageKindEntry } from "@/workbenches/registry";

/** What the plus needs of the Add page panel: the same kinds and machine lists its group uses. */
export interface AddPageSource {
  kinds: PageKindEntry[];
  profilesOf: (kind: string) => MachineProfileRow[];
  /** Adds a page of `kind` with the machine `profile` (empty for none). */
  onAdd: (kind: string, profile: string) => void;
  /** Shows the slot whole (`show_add_page_slot`): the room in px the list needs on screen. */
  onShowSlot: (room: { width: number; height: number }) => void;
}

const NAME = "Add page";
const BOX = "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)";
const ROW =
  "flex w-full cursor-pointer items-center rounded-[5px] outline-none hover:bg-[var(--row-hover)] focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]";

/**
 * The plus at the next page's place and the page kinds listed directly under it
 * (`specs/7v46-add-page-plus`, UX notes §2 and §3): screen-sized chrome centred in the Add page
 * slot, no popup. A press on a kind row adds a page of it through the panel's own command, and
 * stores the kind as the panel's group does; an output kind shows its machine on a line of its own
 * that opens the machine list inline (a pick only chooses). Not drawn when the slot is out of view
 * or too small (`plusLayout`); the list hides whole when the slot is smaller than the block.
 */
export function AddPagePlus({
  slot,
  view,
  before,
  activeId,
  source,
}: {
  slot: AddPageSlot | null;
  view: { width: number; height: number };
  /** The right edge of the page the slot follows (`edgeBefore`), in screen px. */
  before: number;
  /** The active page: another one becoming active closes an open machine list. */
  activeId: string;
  source: AddPageSource;
}) {
  // A pick or an add changes what `localStorage` holds; the rows read it again.
  const [, reread] = useReducer((n: number) => n + 1, 0);
  const [stop, setStop] = useState<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const coarse = typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true;
  const outputs = source.kinds.filter(hasMachine).length;
  const layout = plusLayout(slot, coarse, view, before, source.kinds.length, outputs);
  if (layout === null) return null;
  const marked = firstKind(source.kinds, storedKind());
  const machineOf = (kind: PageKindEntry) => machineOfKind(kind, source.profilesOf, storedMachine);
  const add = (kind: PageKindEntry) => {
    storeKind(kind.id);
    reread();
    source.onAdd(kind.id, machineOf(kind)?.id ?? "");
  };
  const press = () => {
    const kind = source.kinds.find((k) => k.id === marked);
    if (layout.list !== null && kind) add(kind);
    else source.onShowSlot(listRoom(source.kinds.length, outputs, coarse));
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
    if (event.defaultPrevented) return;
    const all = stops();
    const to = listTarget(event.key, all.indexOf(target), all.length);
    if (to === null) return;
    event.preventDefault();
    all[to]?.focus();
  };
  // One roving Tab stop: the last focused button, entering on the marked kind.
  const rove = stop ?? `k:${marked}`;
  const glyph = plusGlyph(layout.plus.size);
  return (
    <>
      <Tooltip side="bottom" content={NAME}>
        <button
          type="button"
          data-add-page-plus=""
          aria-label={NAME}
          // A press on the plus never reaches the canvas tools (criterion 5).
          onPointerDown={(event) => event.stopPropagation()}
          onContextMenu={(event) => event.preventDefault()}
          onClick={press}
          className="pointer-events-auto absolute flex cursor-pointer items-center justify-center rounded-[8px] border bg-[var(--toolbar-bg)] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-[var(--editor-accent)]"
          style={{ left: layout.plus.left, top: layout.plus.top, width: layout.plus.size, height: layout.plus.size, borderColor: BOX }}
        >
          <Plus size={glyph.size} strokeWidth={glyph.stroke} absoluteStrokeWidth aria-hidden />
        </button>
      </Tooltip>
      {layout.list && (
        <div
          ref={list}
          role="group"
          aria-label={NAME}
          data-add-page-list=""
          className="pointer-events-auto absolute flex flex-col rounded-[8px] border bg-[var(--toolbar-bg)] p-[2px] text-[var(--toolbar-icon)]"
          style={{ left: layout.list.left, top: layout.list.top, width: layout.list.width, borderColor: BOX }}
          onPointerDown={(event) => event.stopPropagation()}
          onContextMenu={(event) => event.preventDefault()}
          onKeyDown={onKey}
        >
          {source.kinds.map((kind) => {
            const machine = machineOf(kind);
            const profiles = hasMachine(kind) ? source.profilesOf(kind.id) : [];
            const isMarked = kind.id === marked;
            const key = `k:${kind.id}`;
            return (
              <div key={kind.id} className="flex flex-col">
                <button
                  type="button"
                  data-list-stop=""
                  data-kind={kind.id}
                  aria-label={`Add ${kind.label} page`}
                  aria-current={isMarked ? "true" : undefined}
                  aria-description={hasMachine(kind) && profiles.length === 0 ? "No machines" : undefined}
                  tabIndex={rove === key ? 0 : -1}
                  onFocus={() => setStop(key)}
                  onClick={() => add(kind)}
                  className={`${ROW} h-9 gap-2 px-2 text-sm pointer-coarse:h-11 ${isMarked ? "bg-[var(--value-fill)] shadow-[inset_3px_0_0_var(--editor-accent)]" : ""}`}
                >
                  {createElement(glyphOf(kind.icon), { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true, "aria-hidden": true })}
                  <span>{kind.label}</span>
                </button>
                {hasMachine(kind) &&
                  (profiles.length === 0 ? (
                    <div className="flex h-6 items-center pl-8 pr-2 text-xs text-[var(--panel-muted-fg)] pointer-coarse:h-9">No machines</div>
                  ) : (
                    <MachineLine
                      // Another page becoming active closes an open list (criterion 34).
                      key={`${kind.id}:${activeId}`}
                      kind={kind}
                      profiles={profiles}
                      shown={machine}
                      stopKey={`m:${kind.id}`}
                      rove={rove}
                      onStop={setStop}
                      onPick={(id) => {
                        storeMachine(kind.id, id);
                        reread();
                        requestAnimationFrame(() =>
                          list.current?.querySelector<HTMLElement>(`[data-machine-line="${CSS.escape(kind.id)}"]`)?.focus(),
                        );
                      }}
                    />
                  ))}
              </div>
            );
          })}
        </div>
      )}
    </>
  );
}

/** The machine line under an output kind's row and its inline list (criterion 37): the shown
 * machine's name and a chevron; a pick only chooses. */
function MachineLine({
  kind,
  profiles,
  shown,
  stopKey,
  rove,
  onStop,
  onPick,
}: {
  kind: PageKindEntry;
  profiles: MachineProfileRow[];
  shown: MachineProfileRow | null;
  stopKey: string;
  rove: string;
  onStop: (key: string) => void;
  onPick: (id: string) => void;
}) {
  const rows: PickRow[] = profiles.map((p) => ({ id: p.id, name: p.name, detail: "", status: workArea(p), selected: p.id === shown?.id }));
  const name = shown?.name ?? "";
  return (
    <InlinePickList
      label={name}
      rows={rows}
      onPick={onPick}
      className=""
      closeOnOutside
      listLabel={`${kind.label} machines`}
      listClassName="max-h-[188px] overflow-y-auto rounded-[5px] p-1 pointer-coarse:max-h-[228px]"
      renderTrigger={(trigger) => (
        <Tooltip side="bottom" content={name}>
          <button
            ref={trigger.buttonRef}
            type="button"
            data-list-stop=""
            data-machine-line={kind.id}
            aria-label={`${kind.label} machine: ${name}`}
            aria-expanded={trigger.open}
            aria-controls={trigger.controls}
            tabIndex={rove === stopKey ? 0 : -1}
            onFocus={() => onStop(stopKey)}
            onClick={trigger.press}
            onKeyDown={trigger.onKeyDown}
            className={`${ROW} h-6 gap-1 pl-8 pr-2 text-xs text-[var(--panel-muted-fg)] pointer-coarse:h-9`}
          >
            <span className="min-w-0 flex-1 truncate text-left">{name}</span>
            {trigger.open ? <ChevronUp size={12} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : <ChevronDown size={12} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />}
          </button>
        </Tooltip>
      )}
    />
  );
}
