import { ChevronDown, ChevronUp, Plus, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { fieldClass, SMALL_GLYPH } from "@/components/ui/looks";
import { SearchField } from "@/components/ui/search-field";
import {
  buildItems,
  type ChoiceLine,
  decodeChoice,
  defaultChoice,
  noMatchText,
  type PickAxis,
  type PickGroup,
  type PickItem,
  type PickListing,
  type PickRow,
  pickable,
  releaseLine,
  variantsText,
} from "@/lib/machinePick";

/** A pick: the row, the variant ids chosen (empty for a built-in or a pass-through pick), where it came from. */
type OnPick = (entry: string, variants: string, family: string, source: "database" | "builtin", row: PickRow) => boolean | void;

const BOX =
  "flex flex-col gap-1 rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2";

/**
 * The variant choice of an entry (UX 10.4): per axis a radio group of 28 px rows, then the result
 * line ("<W> × <H> mm · <format>", or the reason in the invalid colour). Up and Down move and
 * choose without wrapping; Enter calls `onEnter`.
 */
export function VariantChoice({
  axes,
  choice,
  onChange,
  line,
  lineId,
  onEnter,
}: {
  axes: PickAxis[];
  choice: string[];
  onChange: (choice: string[]) => void;
  line: ChoiceLine | null;
  lineId: string;
  onEnter?: () => void;
}) {
  const ids = useId();
  const move = (event: KeyboardEvent<HTMLDivElement>, axis: PickAxis, at: number) => {
    if (event.key === "Enter") {
      event.preventDefault();
      onEnter?.();
      return;
    }
    const step = event.key === "ArrowDown" || event.key === "ArrowRight" ? 1 : event.key === "ArrowUp" || event.key === "ArrowLeft" ? -1 : 0;
    if (step === 0) return;
    event.preventDefault();
    const now = axis.choices.findIndex((c) => c.id === choice[at]);
    const next = axis.choices[now + step];
    if (!next) return;
    onChange(choice.map((id, i) => (i === at ? next.id : id)));
    const group = event.currentTarget;
    requestAnimationFrame(() => group.querySelector<HTMLElement>(`[data-choice="${CSS.escape(next.id)}"]`)?.focus());
  };
  return (
    <>
      {axes.map((axis, at) => (
        <div key={axis.name} className="flex flex-col">
          <span id={`${ids}-${axis.name}`} className="text-xs text-[var(--panel-muted-fg)]">
            {axis.label}
          </span>
          <div role="radiogroup" aria-labelledby={`${ids}-${axis.name}`} onKeyDown={(event) => move(event, axis, at)}>
            {axis.choices.map((c) => {
              const checked = choice[at] === c.id;
              return (
                <div
                  key={c.id}
                  role="radio"
                  aria-checked={checked}
                  data-choice={c.id}
                  tabIndex={checked ? 0 : -1}
                  className="flex h-7 cursor-default items-center rounded-[5px] px-2 text-xs text-[var(--toolbar-icon)] shadow-[inset_3px_0_0_transparent] hover:bg-[var(--editor-accent-hover)] aria-checked:bg-[var(--value-fill)] aria-checked:shadow-[inset_3px_0_0_var(--editor-accent)] pointer-coarse:h-9"
                  onClick={() => onChange(choice.map((id, i) => (i === at ? c.id : id)))}
                >
                  {c.name}
                </div>
              );
            })}
          </div>
        </div>
      ))}
      <p
        id={lineId}
        className={`text-xs tabular-nums ${line !== null && "error" in line ? "text-[var(--field-invalid)]" : "text-[var(--panel-muted-fg)]"}`}
      >
        {line === null ? "" : "line2" in line ? line.line2 : line.error}
      </p>
    </>
  );
}

/**
 * The open machine pick (`specs/cac8` slice 3, UX notes section 10): a search field, the rows of
 * the families as two-line rows (the unavailable ones with their reason, not hidden) and, for an
 * entry with variants, a box in place of the list. A pick hands the entry and the choice to
 * `onPick`; nothing is written here. `variants="pass"` hands an entry with axes on without the
 * box, for a caller that shows the axes itself (the Add page group).
 */
export function MachinePick({
  label = "Add machine",
  listing,
  groups,
  release: given,
  headings = false,
  variants = "box",
  choiceLine,
  onPick,
  onCancel,
}: {
  /** The pick's group name. */
  label?: string;
  /** The rows of one family (a pick with no heading), or `groups` for several. */
  listing?: PickListing;
  groups?: PickGroup[];
  /** The release the copy names, with `groups`. */
  release?: PickListing["release"];
  headings?: boolean;
  variants?: "box" | "pass";
  /** The session's JSON for the choice `variants` of entry `entry` of `family`. */
  choiceLine: (entry: string, variants: string, family: string) => string;
  onPick: OnPick;
  onCancel: () => void;
}) {
  const model: PickGroup[] = groups ?? [{ family: "", word: "", database: listing?.rows ?? [], builtIn: [] }];
  const release = given ?? listing?.release ?? { tag: "", commit: "" };
  return (
    <Pick
      label={label}
      model={model}
      release={release}
      headings={headings}
      variants={variants}
      choiceLine={choiceLine}
      onPick={onPick}
      onCancel={onCancel}
    />
  );
}

function Pick({
  label,
  model,
  release,
  headings,
  variants,
  choiceLine,
  onPick,
  onCancel,
}: {
  label: string;
  model: PickGroup[];
  release: PickListing["release"];
  headings: boolean;
  variants: "box" | "pass";
  choiceLine: (entry: string, variants: string, family: string) => string;
  onPick: OnPick;
  onCancel: () => void;
}) {
  const [query, setQuery] = useState("");
  const [box, setBox] = useState<{ item: Extract<PickItem, { kind: "row" }> } | null>(null);
  const [choice, setChoice] = useState<string[]>([]);
  const [active, setActive] = useState<string | null>(null);
  const [restore, setRestore] = useState<string | null>(null);
  const [status, setStatus] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const boxRef = useRef<HTMLDivElement>(null);
  const lineId = useId();
  const items = buildItems(model, query, headings);
  const rows = items.filter((i): i is Extract<PickItem, { kind: "row" }> => i.kind === "row");
  const tabKey = rows.some((r) => r.key === active) ? active : (rows[0]?.key ?? null);
  const line = box ? decodeChoice(choiceLine(box.item.row.id, variantsText(choice), box.item.family)) : null;
  const addable = line !== null && "line2" in line;

  const focusRow = (key: string | undefined) => {
    if (key === undefined) return;
    setActive(key);
    list.current?.querySelector<HTMLElement>(`[data-key="${CSS.escape(key)}"]`)?.focus();
  };
  const choose = (item: Extract<PickItem, { kind: "row" }>) => {
    if (!pickable(item.row)) return;
    if (item.source === "database" && item.row.axes.length > 0 && variants === "box") {
      setBox({ item });
      setChoice(defaultChoice(item.row));
      return;
    }
    onPick(item.row.id, "", item.family, item.source, item.row);
  };
  const cancelBox = () => {
    if (box) setRestore(box.item.key);
    setBox(null);
  };
  const addBox = () => {
    if (box && addable) onPick(box.item.row.id, variantsText(choice), box.item.family, "database", box.item.row);
  };

  useEffect(() => {
    search.current?.focus();
  }, []);
  useEffect(() => {
    boxRef.current?.querySelector<HTMLElement>('[role="radio"][aria-checked="true"]')?.focus();
  }, [box]);
  useEffect(() => {
    if (box === null && restore !== null) {
      focusRow(restore);
      setRestore(null);
    }
    // Back from the box: the focus goes to the entry's row once.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [box, restore]);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const timer = setTimeout(() => setStatus(rows.length === 0 ? noMatchText(query) : rows.length === 1 ? "1 machine" : `${rows.length} machines`), 500);
    return () => clearTimeout(timer);
    // The live region follows the search text once it stops changing.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [query, rows.length]);

  const onSearchKey = (event: KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      focusRow(tabKey ?? undefined);
    } else if (event.key === "Enter") {
      event.preventDefault();
      const first = rows.find((r) => pickable(r.row));
      if (first) choose(first);
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (query !== "") setQuery("");
      else onCancel();
    }
  };
  const onListKey = (event: KeyboardEvent<HTMLDivElement>) => {
    const key = (event.target as HTMLElement).dataset.key;
    const at = rows.findIndex((r) => r.key === key);
    if (at < 0) return;
    const target =
      event.key === "ArrowDown" ? at + 1 : event.key === "ArrowUp" ? at - 1 : event.key === "Home" ? 0 : event.key === "End" ? rows.length - 1 : null;
    if (target !== null) {
      event.preventDefault();
      if (target < 0) search.current?.focus();
      else focusRow(rows[Math.min(target, rows.length - 1)]?.key);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      choose(rows[at]);
    } else if (event.key === "Escape") {
      event.preventDefault();
      onCancel();
    } else if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
      // A printable character goes to the search field and is typed there (the Fonts tab).
      event.preventDefault();
      setQuery((old) => old + event.key);
      search.current?.focus();
    }
  };

  return (
    <div
      role="group"
      aria-label={label}
      className="flex flex-col gap-1"
      onKeyDown={(event) => {
        // The Add page group adds on Enter and closes on Escape; inside the pick neither may reach it.
        event.stopPropagation();
      }}
    >
      {box ? (
        <div
          ref={boxRef}
          className={BOX}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault();
              cancelBox();
            }
          }}
        >
          <span className="text-xs font-semibold text-[var(--toolbar-icon)]">{box.item.row.name}</span>
          <VariantChoice
            axes={box.item.row.axes}
            choice={choice}
            onChange={setChoice}
            line={line}
            lineId={lineId}
            onEnter={addBox}
          />
          <div className={`grid gap-2 ${addable ? "grid-cols-2" : "grid-cols-1"}`}>
            <Button icon={X} onClick={cancelBox}>
              Cancel
            </Button>
            {addable ? (
              <Button variant="primary" icon={Plus} aria-describedby={lineId} onClick={addBox}>
                Add
              </Button>
            ) : null}
          </div>
        </div>
      ) : (
        <>
          <SearchField
            aria-label="Search machines"
            placeholder="Search machines"
            clearLabel="Clear search"
            value={query}
            onValue={setQuery}
            inputRef={search}
            className="w-full"
            onKeyDown={onSearchKey}
          />
          <div
            ref={list}
            role="listbox"
            aria-label="Machines to add"
            className="max-h-[320px] overflow-y-auto overscroll-contain [scrollbar-width:thin]"
            onKeyDown={onListKey}
          >
            {items.map((item) => (
              <ItemView key={item.key} item={item} tabKey={tabKey} onChoose={choose} onFocus={setActive} />
            ))}
            {rows.length === 0 ? (
              <p className="px-2 py-1 text-xs text-[var(--panel-muted-fg)]">{noMatchText(query)}</p>
            ) : null}
          </div>
          <p className="flex h-6 items-center text-xs text-[var(--panel-muted-fg)]">{releaseLine({ release })}</p>
          <span role="status" aria-live="polite" className="sr-only">
            {status}
          </span>
        </>
      )}
    </div>
  );
}

function ItemView({
  item,
  tabKey,
  onChoose,
  onFocus,
}: {
  item: PickItem;
  tabKey: string | null;
  onChoose: (item: Extract<PickItem, { kind: "row" }>) => void;
  onFocus: (key: string) => void;
}) {
  if (item.kind === "heading") {
    const Glyph = item.icon;
    return (
      <div
        role="presentation"
        className="sticky top-0 z-10 flex h-6 items-center gap-1 bg-[var(--panel-bg)] px-2 text-xs font-semibold text-[var(--panel-muted-fg)]"
      >
        {Glyph ? <Glyph size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : null}
        <span className="flex-1">{item.word}</span>
        <span className="font-normal tabular-nums">{item.count}</span>
      </div>
    );
  }
  if (item.kind === "caption") {
    return (
      <div role="presentation" className="px-2 pt-1 text-[11px] text-[var(--panel-muted-fg)]">
        {item.text}
      </div>
    );
  }
  const { row } = item;
  const ok = pickable(row);
  const fault = row.state === "unreadable";
  return (
    <div
      role="option"
      aria-selected={false}
      aria-disabled={ok ? undefined : true}
      aria-description={ok ? undefined : row.line2}
      aria-label={`${row.name}, ${row.line2}`}
      data-key={item.key}
      tabIndex={item.key === tabKey ? 0 : -1}
      className={`flex min-h-10 flex-col justify-center rounded-[5px] px-2 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-11 ${
        ok ? "cursor-pointer text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]" : "cursor-default text-[var(--panel-muted-fg)]"
      }`}
      onClick={() => onChoose(item)}
      onFocus={() => onFocus(item.key)}
      onMouseEnter={(event) => {
        // The full name is a tooltip only when it is cut.
        const name = event.currentTarget.firstElementChild as HTMLElement | null;
        event.currentTarget.title = name && name.scrollWidth > name.clientWidth ? row.name : "";
      }}
    >
      <span className={`truncate text-xs ${ok ? "text-[var(--toolbar-icon)]" : "text-[var(--panel-muted-fg)]"}`}>{row.name}</span>
      <span className={`truncate text-[11px] tabular-nums ${fault ? "text-[var(--field-invalid)]" : "text-[var(--panel-muted-fg)]"}`}>
        {row.line2}
      </span>
    </div>
  );
}

/**
 * The full-width Add machine button and, under it while open, the pick (UX 10.1). `load` reads the
 * groups and the release only while the pick is open. A pick that `onPick` accepts (anything but
 * `false`) closes it. Escape and Cancel give the focus back to the button; Tab out closes.
 */
export function MachinePickTrigger({
  load,
  headings = true,
  variants = "box",
  choiceLine,
  onPick,
}: {
  load: () => { groups: PickGroup[]; release: PickListing["release"] };
  headings?: boolean;
  variants?: "box" | "pass";
  choiceLine: (entry: string, variants: string, family: string) => string;
  onPick: OnPick;
}) {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const wrapper = useRef<HTMLDivElement>(null);
  const panelId = useId();
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) requestAnimationFrame(() => button.current?.focus());
  };
  const loaded = open ? load() : null;
  return (
    <div
      ref={wrapper}
      className="flex flex-col gap-1"
      onKeyDown={(event) => {
        // The button's Enter and Space press it; they must not add in the Add page group.
        if (open || event.key === "Enter" || event.key === " ") event.stopPropagation();
      }}
      onBlur={(event) => {
        const next = event.relatedTarget as Node | null;
        if (open && next && !wrapper.current?.contains(next)) setOpen(false);
      }}
    >
      <button
        ref={button}
        type="button"
        className={fieldClass({ extra: "flex h-7 w-full items-center justify-start gap-1 px-2 text-sm pointer-coarse:min-h-9" })}
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        onClick={() => setOpen((was) => !was)}
      >
        <Plus size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
        Add machine
        {open ? <ChevronUp {...SMALL_GLYPH} aria-hidden /> : <ChevronDown {...SMALL_GLYPH} aria-hidden />}
      </button>
      {loaded ? (
        <div id={panelId}>
          <MachinePick
            groups={loaded.groups}
            release={loaded.release}
            headings={headings}
            variants={variants}
            choiceLine={choiceLine}
            onCancel={() => close(true)}
            onPick={(entry, chosen, family, source, row) => {
              const done = onPick(entry, chosen, family, source, row);
              if (done !== false) setOpen(false);
              return done;
            }}
          />
        </div>
      ) : null}
    </div>
  );
}
