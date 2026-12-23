import { History, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { STATE_BUTTON_CLASS, Thumbnail } from "@/components/panel/WorkspaceTreeRow";
import { GLYPH, buttonClass } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import type { ThumbnailState } from "@/hooks/useWorkspace";
import { RECENT_HOLD_MS, RecentHold, type RecentRow, focusAfterRemove } from "@/lib/cloudRecent";
import { cloud_recent_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

const ICON =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-disabled:opacity-40 pointer-coarse:size-9";

/** A changed list right after an own action goes through under the pointer (ux-notes 21.2). */
const OWN_MS = 2_000;

/** One Recent row as the section draws it. */
export interface RecentRowView extends RecentRow {
  /** Line 2 replaced by a state ("Receiving...", "Not available offline"), else `line`. */
  shownLine: string;
  /** The row button's name with its state. */
  stateLabel: string;
  /** Why a press does nothing ("" when it opens). */
  greyed: string;
  /** Receiving: Cancel replaces Remove, with this name. */
  cancel: string;
  thumbnail: ThumbnailState | null;
}

export interface CloudRecentProps {
  /** "Recent on cloud.lan". */
  name: string;
  rows: RecentRowView[];
  /** Why Remove and Clear list are greyed (another tab is the device), "" when they run. */
  actionsGreyed: string;
  onOpen: (row: RecentRowView, keyboard: boolean) => void;
  onRemove: (row: RecentRowView) => void;
  onClear: (keyboard: boolean) => void;
  onCancel: () => void;
  /** The keyboard goes to the section's workspace list (the list left, ux-notes 21.5). */
  focusWorkspaces: () => void;
}

/** A cloud section's Recent (`specs/yccg-cloud` c3, ux-notes 21.1, 21.2, 21.5, 21.9): the header
 * with Clear list, then up to 12 rows of 39n4's look with the thumbnail slot, newest first.
 * Arriving changes wait while the pointer is over the list, at most 10 s. Hidden while empty. */
export function CloudRecent({ name, rows, actionsGreyed, onOpen, onRemove, onClear, onCancel, focusWorkspaces }: CloudRecentProps) {
  const list = useRef<HTMLUListElement>(null);
  const hold = useRef(new RecentHold());
  const ownAt = useRef(0);
  const [over, setOver] = useState(false);
  const [, setWoken] = useState(0);
  const now = Date.now();
  const shown = hold.current.look(rows, over, now - ownAt.current < OWN_MS, now) as RecentRowView[];
  const holding = hold.current.holding();
  // A held change goes through at the hold's end even with the pointer still over the list.
  useEffect(() => {
    if (!holding) {
      return undefined;
    }
    const timer = window.setTimeout(() => setWoken((n) => n + 1), RECENT_HOLD_MS);
    return () => window.clearTimeout(timer);
  }, [holding]);
  // The drawn rows take the newest states of the same documents (receiving, offline).
  const drawn = shown.map((row) => rows.find((r) => r.document === row.document) ?? row);
  // After Remove the focus goes to the row named here once the removed row has left the drawn
  // list (UX review of c2/c3, M2: a look before that commit found the old row, or none).
  const afterRemove = useRef<{ removed: string; focus: string } | null>(null);
  useEffect(() => {
    const pending = afterRemove.current;
    if (!pending || drawn.some((row) => row.document === pending.removed)) {
      return;
    }
    afterRemove.current = null;
    const target = list.current?.querySelector<HTMLElement>(`[data-recent-open="${pending.focus}"]`);
    if (target) {
      target.focus();
    } else {
      focusWorkspaces();
    }
  });
  if (drawn.length === 0) {
    return null;
  }
  const greyed = actionsGreyed !== "";
  return (
    <section aria-label={name} className="mt-3 flex flex-col">
      <div className="flex min-h-7 items-center gap-1">
        <p className="flex-1 text-xs font-semibold text-[var(--toolbar-icon)]">{cloud_recent_text("heading")}</p>
        <Tooltip side="left" content={greyed ? actionsGreyed : cloud_recent_text("clear-tooltip")}>
          <button
            type="button"
            className={buttonClass("secondary", "bar")}
            aria-description={greyed ? actionsGreyed : cloud_recent_text("clear-tooltip")}
            aria-disabled={greyed || undefined}
            onClick={(event) => {
              if (greyed) {
                return;
              }
              ownAt.current = Date.now();
              onClear(event.detail === 0);
              if (event.detail === 0) {
                focusWorkspaces();
              }
            }}
          >
            {cloud_recent_text("clear")}
          </button>
        </Tooltip>
      </div>
      <ul ref={list} className="flex flex-col" onPointerEnter={() => setOver(true)} onPointerLeave={() => setOver(false)}>
        {drawn.map((row, index) => (
          <li key={row.document} className="flex h-10 items-center gap-1 pointer-coarse:h-11">
            <Tooltip side="left" content={row.greyed || row.tooltip}>
              <button
                type="button"
                data-recent-open={row.document}
                aria-label={row.stateLabel}
                aria-disabled={row.greyed !== "" || undefined}
                aria-description={row.greyed !== "" ? row.greyed : undefined}
                onClick={(event) => {
                  if (row.greyed !== "" || row.cancel !== "") {
                    return;
                  }
                  ownAt.current = Date.now();
                  onOpen(row, event.detail === 0);
                }}
                className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-[5px] px-1 text-left outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              >
                {/* A greyed row dims its picture only; its words keep their contrast (S8). */}
                <span className={`flex shrink-0 ${row.greyed !== "" ? "opacity-55" : ""}`}>
                  <Thumbnail state={row.thumbnail} />
                </span>
                <span className="flex min-w-0 flex-col">
                  <span className="truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
                  <span className="truncate text-xs text-[var(--panel-muted-fg)]" style={{ direction: "rtl", textAlign: "left" }}>
                    {/* Cut at the start; the text keeps its own direction, so "Receiving..." keeps
                        its dots at the end (UX review of c2/c3, M4). */}
                    <bdi>{row.shownLine}</bdi>
                  </span>
                </span>
              </button>
            </Tooltip>
            {row.cancel !== "" ? (
              <button type="button" className={STATE_BUTTON_CLASS} aria-label={row.cancel} onClick={onCancel}>
                {cloud_recent_text("cancel")}
              </button>
            ) : (
              <Tooltip side="left" content={greyed ? actionsGreyed : row.remove}>
                <button
                  type="button"
                  aria-label={row.remove}
                  aria-disabled={greyed || undefined}
                  aria-description={greyed ? actionsGreyed : undefined}
                  onClick={() => {
                    if (greyed) {
                      return;
                    }
                    ownAt.current = Date.now();
                    const next = focusAfterRemove(index, drawn.length);
                    if (next === "workspaces") {
                      onRemove(row);
                      focusWorkspaces();
                      return;
                    }
                    // The next row's open button, else the previous one's: by document, after
                    // the commit (`next.row` counts the list without the removed row).
                    const rest = drawn.filter((r) => r.document !== row.document);
                    afterRemove.current = { removed: row.document, focus: rest[next.row]?.document ?? "" };
                    onRemove(row);
                  }}
                  className={ICON}
                >
                  <X {...GLYPH} aria-hidden />
                </button>
              </Tooltip>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

/** "Keep a recent list" in My devices (criterion 50 c, ux-notes 21.5): pressed by default, greyed
 * in a tab that is not the device. */
export function KeepRecentToggle({
  on,
  greyed,
  onChange,
  onReturnFocus,
}: {
  on: boolean;
  greyed: string;
  onChange: (on: boolean) => void;
  onReturnFocus: () => void;
}) {
  return (
    <ToggleButton
      icon={History}
      label={cloud_recent_text("keep")}
      tooltip={greyed || cloud_recent_text("keep-tooltip")}
      pressed={on}
      onPressedChange={onChange}
      onReturnFocus={onReturnFocus}
      extra={{
        "aria-description": greyed || cloud_recent_text("keep-tooltip"),
        ...(greyed ? { "aria-disabled": "true" } : {}),
      }}
    />
  );
}
