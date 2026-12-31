import { ChevronDown, ChevronUp, type LucideIcon } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import {
  createElement,
  type ElementType,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  type Ref,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { Tooltip } from "@/components/ui/tooltip";
import { focusAfterLoss } from "@/lib/pickFocus";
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
  /** The whole second line for the tooltip and the accessible name when `status` is a cut or
   * shortened form of it (the full address, the full refusal). */
  statusFull?: string;
  /** A group heading, not a choice (`specs/0171`). */
  heading?: boolean;
  /** The caption of the group the row sits under (a non-focusable line above its run of rows). */
  group?: string;
  /** The heading's glyph, or the symbol left of a row's name (16 px). */
  icon?: ElementType;
  /** The row is the chosen one: `aria-selected`, the selected look, and the list opens on it. */
  selected?: boolean;
  /** A second line under the name (11 px muted), such as "Untested on hardware" (`specs/t049`
   * UX 3); the row's accessible name is then "name, detail, status". */
  status?: string;
  /** The row is shown but cannot be picked (`aria-disabled`; its `status` is the reason, read as
   * the row's description and drawn in the invalid colour). The arrows still reach it. */
  disabled?: boolean;
  /** The row's accessible name where the shown detail does not say it all. */
  ariaLabel?: string;
  /** A long detail is cut at its end and the name keeps at least 96 px (the Head pick,
   * `specs/qg91-machine-heads` HU20); otherwise the detail keeps its width. */
  cutDetail?: boolean;
  /** `false`: no tooltip, the row shows its whole label (the Connector pick, `specs/yccg-cloud`
   * ux-notes 22.13); otherwise the name is the tooltip. */
  tooltip?: false;
}


/** A row's wrapper without a tooltip: the row alone. */
function NoTip({ children }: { children: ReactNode; side?: string; content?: ReactNode }) {
  return <>{children}</>;
}

/** What a symbol-button trigger needs to open and close the list (`specs/0173` UX notes 5.5). */
export interface PickTrigger {
  open: boolean;
  /** The id of the list, for `aria-controls`. */
  controls: string;
  press: () => void;
  /** Down moves into the list once it has rows. */
  onKeyDown: (event: ReactKeyboardEvent) => void;
  buttonRef: Ref<HTMLButtonElement>;
}

/**
 * A full-width button that opens an inline list (no popup) under it (`specs/0100` criteria 15
 * and 25, the "Place clone on" pattern of `0099`): Enter or Space opens with focus on the chosen
 * row, else the first; Up, Down, Home and End move; a letter jumps to the next row starting with
 * it; Enter, Space or a press chooses; Escape closes, changes nothing and returns focus to the
 * button; Tab leaves and closes.
 *
 * With `renderTrigger` a symbol button stands beside `lead` (a field) instead of the full-width
 * button, and the list opens under both. `onClose` tells every way the list closes; with
 * `closeOnOutside` a press or focus outside closes it as well. The rows may change while it is
 * open: a focused row that leaves hands the focus to the next row, else the previous, else the
 * button, and rows that arrive never take the focus (`specs/0173` UX notes 5.5).
 */
export function InlinePickList({
  label,
  ariaLabel,
  rows,
  onPick,
  className,
  icon: Icon,
  onOpen,
  onClose,
  emptyNote,
  emptyAction,
  lead,
  renderTrigger,
  closeOnOutside = false,
  listLabel,
  dense = false,
  listClassName,
  name,
  initiallyOpen = false,
  replacement,
  reopen = 0,
  describedBy,
  invalid = false,
  busy = false,
  greyed,
  labelFull,
  cutStartAfter,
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
  /** Called each time the list closes, however it closes. */
  onClose?: () => void;
  /** A muted line above the rows that no press chooses ("No ports found"). */
  emptyNote?: string;
  /** A control beside the note, such as Try again. */
  emptyAction?: ReactNode;
  /** The field the symbol-button trigger stands beside. */
  lead?: ReactNode;
  /** A symbol button in place of the full-width one. */
  renderTrigger?: (trigger: PickTrigger) => ReactNode;
  /** A press or focus outside the list and its button closes it. */
  closeOnOutside?: boolean;
  /** The list's accessible name when it differs from the label. */
  listLabel?: string;
  /** 28 px rows instead of 36. */
  dense?: boolean;
  /** The class of the open list when it differs from the default (a 244 px list under a 72 px button). */
  listClassName?: string;
  /** The button's `data-pick-list` name, for a caller that finds it again (focus after a pick). */
  name?: string;
  /** The list is open when it mounts (back from a confirm that was cancelled); `onOpen` runs. */
  initiallyOpen?: boolean;
  /** A box shown under the row in place of the list (the confirm of a pick). The button then
   * stands expanded and keeps its place; a press, or Escape on it, calls `onCancel`. */
  replacement?: { content: ReactNode; onCancel: () => void };
  /** When this number changes the list opens afresh (`onOpen` runs) and the button takes the
   * focus: back from a cancelled confirm. */
  reopen?: number;
  /** The id of a line that explains the pick's refusal: `aria-describedby` on the button. */
  describedBy?: string;
  /** The pick's value was refused: `aria-invalid` on the button. */
  invalid?: boolean;
  /** A write waits for its answer: `aria-busy` on the button, and a press opens nothing. */
  busy?: boolean;
  /** Why the pick cannot be opened now: the button stays in the Tab order, greyed, and its tooltip
   * and description say it. */
  greyed?: string;
  /** The whole label, the button's tooltip and accessible name, where the shown one may be cut. */
  labelFull?: string;
  /** The start of `label` that stays whole; what follows is cut at its start, not at its end. */
  cutStartAfter?: string;
}) {
  const [open, setOpen] = useState(initiallyOpen);
  const button = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  // The confirm that replaces the list: the button controls it while it is shown.
  const boxId = useId();
  useEffect(() => {
    if (initiallyOpen) onOpen?.();
    // Once, when the list mounts open.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  // A list with group captions draws 28 px rows (UX notes of `0170` section 2); the others keep 36.
  const grouped = rows.some((row) => row.group !== undefined && row.group !== "");
  const options = () =>
    Array.from(listRef.current?.querySelectorAll<HTMLElement>("[role=option]") ?? []);
  /** Whether a node is the list or its button: the field beside the button is outside. */
  const inside = (node: Node | null) =>
    node !== null && ((button.current?.contains(node) ?? false) || (panelRef.current?.contains(node) ?? false));
  const close = () => {
    setOpen(false);
    onClose?.();
  };
  const reopened = useRef(reopen);
  useLayoutEffect(() => {
    if (reopened.current === reopen) return;
    reopened.current = reopen;
    setOpen(true);
    onOpen?.();
    button.current?.focus();
    // Only a new `reopen` counts.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [reopen]);
  const toggle = () => {
    if (busy || greyed !== undefined) return;
    if (replacement) {
      replacement.onCancel();
      return;
    }
    if (open) {
      close();
      return;
    }
    setOpen(true);
    onOpen?.();
    requestAnimationFrame(() =>
      options()[openingIndex(rows.filter((row) => !row.heading).map((row) => row.selected === true))]?.focus(),
    );
  };
  const pick = (id: string) => {
    close();
    onPick(id);
  };
  // The focused row, and the rows of the last render: a row that leaves hands the focus on.
  const focusedId = useRef<string | null>(null);
  const lastIds = useRef<string[]>([]);
  useLayoutEffect(() => {
    const ids = rows.filter((r) => !r.heading).map((r) => r.id);
    const gone = focusedId.current;
    if (open && gone !== null && !ids.includes(gone)) {
      const active = document.activeElement;
      if (active === document.body || (active !== null && panelRef.current?.contains(active))) {
        const next = focusAfterLoss(lastIds.current, ids, gone);
        const target = next === null ? button.current : options().find((el) => el.dataset.id === next);
        target?.focus();
      }
      focusedId.current = null;
    }
    lastIds.current = ids;
  });
  // An open list is an open search where the list asks for it: a press or focus outside closes.
  useEffect(() => {
    if (!open || !closeOnOutside) return undefined;
    const outside = (event: Event) => {
      if (!inside(event.target as Node)) close();
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
    // `close` only reads `onClose`, which the page passes afresh each render.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [open, closeOnOutside]);
  const trigger = renderTrigger?.({
    open: open || replacement !== undefined,
    controls: replacement ? boxId : listId,
    press: toggle,
    buttonRef: button,
    onKeyDown: (event) => {
      if (event.key === "Escape" && (open || replacement !== undefined)) {
        // Rows never take the focus on their own, so the button holds it nearly always.
        event.preventDefault();
        event.stopPropagation();
        if (replacement) replacement.onCancel();
        else close();
        return;
      }
      if (event.key === "ArrowDown" && open && options().length > 0) {
        event.preventDefault();
        options()[0]?.focus();
      }
    },
  });
  return (
    <div
      className={renderTrigger ? "flex flex-col gap-1" : "contents"}
      onBlur={(event) => {
        const to = event.relatedTarget as Node | null;
        if (closeOnOutside && open && to !== null && !inside(to)) close();
      }}
    >
      {renderTrigger ? (
        <div className="flex items-start gap-1">
          {lead}
          {trigger}
        </div>
      ) : (
      <Tooltip
        side="left"
        content={
          greyed === undefined ? (
            labelFull
          ) : (
            <>
              <div>{labelFull ?? label}</div>
              <div className="text-muted-foreground">{greyed}</div>
            </>
          )
        }
      >
      <button
        ref={button}
        type="button"
        className={greyed === undefined ? className : `${className} aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`}
        aria-label={ariaLabel ?? labelFull}
        aria-disabled={greyed !== undefined || undefined}
        aria-description={greyed}
        aria-describedby={describedBy}
        aria-invalid={invalid || undefined}
        aria-busy={busy || undefined}
        data-pick-list={name}
        aria-expanded={open}
        aria-controls={replacement ? boxId : listId}
        onClick={toggle}
      >
        {Icon ? <Icon size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> : null}
        {cutStartAfter === undefined ? (
          <span className="min-w-0 truncate">{label}</span>
        ) : (
          <span className="flex min-w-0">
            <span className="shrink-0 whitespace-pre">{cutStartAfter}</span>
            {/* Right to left puts the ellipsis before the text; `bdi` keeps the text's own order. */}
            <span className="min-w-0 truncate" dir="rtl">
              <bdi dir="ltr">{label.slice(cutStartAfter.length)}</bdi>
            </span>
          </span>
        )}
        {open ? (
          <ChevronUp {...SMALL_GLYPH} aria-hidden className="shrink-0" />
        ) : (
          <ChevronDown {...SMALL_GLYPH} aria-hidden className="shrink-0" />
        )}
      </button>
      </Tooltip>
      )}
      {replacement ? <div id={boxId}>{replacement.content}</div> : null}
      {open && greyed === undefined && !replacement && (
        <div
          ref={panelRef}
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
              close();
              button.current?.focus();
            } else if (e.key === "Tab") {
              close();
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
          {emptyNote ? (
            <div className="flex items-center gap-2 px-2 py-1 text-xs text-[var(--panel-muted-fg)]">
              <span role="status" className="min-w-0 flex-1">
                {emptyNote}
              </span>
              {emptyAction}
            </div>
          ) : null}
          <div id={listId} ref={listRef} role="listbox" aria-label={listLabel ?? label}>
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
              const Tip = row.tooltip === false ? NoTip : Tooltip;
              return (
                <Tip
                  key={row.id}
                  side="bottom"
                  content={
                    row.statusFull === undefined ? (
                      row.name
                    ) : (
                      <>
                        <div>{row.name}</div>
                        <div className="text-muted-foreground">{row.statusFull}</div>
                      </>
                    )
                  }
                >
                  <div
                    role="option"
                    aria-selected={row.selected === true}
                    tabIndex={-1}
                    data-id={row.id}
                    aria-label={
                      row.ariaLabel ??
                      (row.status === undefined
                        ? undefined
                        : [row.name, row.detail, row.disabled === true ? "" : (row.statusFull ?? row.status)].filter((t) => t !== "").join(", "))
                    }
                    aria-disabled={row.disabled === true ? true : undefined}
                    aria-description={row.disabled === true ? (row.statusFull ?? row.status) : undefined}
                    className={`flex ${dense || grouped ? "min-h-7" : "min-h-9"} cursor-default items-center gap-2 rounded-[5px] px-2 text-xs hover:bg-[var(--editor-accent-hover)] focus-visible:outline-2 focus-visible:outline-[var(--editor-accent)] pointer-coarse:min-h-11 ${row.selected ? "bg-[var(--value-fill)] shadow-[inset_3px_0_0_var(--editor-accent)]" : ""}`}
                    onFocus={() => {
                      focusedId.current = row.id;
                    }}
                    onClick={() => {
                      if (row.disabled !== true) pick(row.id);
                    }}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        if (row.disabled !== true) pick(row.id);
                      }
                    }}
                  >
                    {Symbol ? <Symbol size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="shrink-0" /> : null}
                    {row.status === undefined ? (
                      <span className={`${row.cutDetail ? "min-w-[96px]" : "min-w-0"} flex-1 truncate`}>{row.name}</span>
                    ) : (
                      <span className="flex min-w-0 flex-1 flex-col py-0.5">
                        <span className="truncate">{row.name}</span>
                        <span
                          className={`truncate text-[11px] ${row.disabled === true ? "text-[var(--field-invalid)]" : "text-[var(--panel-muted-fg)]"}`}
                        >
                          {row.status}
                        </span>
                      </span>
                    )}
                    <span className={`${row.cutDetail ? "min-w-0 truncate" : "shrink-0"} tabular-nums text-[var(--panel-muted-fg)]`}>
                      {row.detail}
                    </span>
                  </div>
                </Tip>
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
        </div>
      )}
    </div>
  );
}
