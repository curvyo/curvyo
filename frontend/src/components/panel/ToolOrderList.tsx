import { Group } from "lucide-react";
import { type DragEvent, type KeyboardEvent, useRef, useState } from "react";

import { CncToolGlyph, type ToolKind } from "@/components/workbench/cncTabParts";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { ToolOrder } from "@/lib/outputView";

const KINDS: readonly string[] = ["flat", "ball", "v_bit", "drill"];

/**
 * A CNC job's tools in the output group (`specs/0161-cnc-output` `ux-notes.md` 21.2), shown only
 * while the job uses two or more: the Group by tool switch, the tools in run order (with Group by
 * tool on: drag a row, or Alt+Up and Alt+Down on the focused one; one Tab stop, Up, Down, Home and
 * End move the focus; off: plain lines) and the stick-out information line.
 */
export function ToolOrderList({
  tools,
  onGroup,
  onMove,
  onReturnFocus,
}: {
  tools: ToolOrder;
  onGroup: (on: boolean) => void;
  onMove: (id: string, to: number) => void;
  onReturnFocus: () => void;
}) {
  const [focus, setFocus] = useState(0);
  const [drop, setDrop] = useState<number | null>(null);
  const dragged = useRef<string | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const editable = tools.group;
  const rows = tools.rows;
  const focusRow = (index: number) => {
    const next = Math.max(0, Math.min(rows.length - 1, index));
    setFocus(next);
    list.current?.querySelectorAll<HTMLElement>("[data-tool-row]")[next]?.focus();
  };
  const onKey = (event: KeyboardEvent, index: number) => {
    if (!editable) return;
    const up = event.key === "ArrowUp";
    const down = event.key === "ArrowDown";
    if (event.altKey && (up || down)) {
      event.preventDefault();
      const to = index + (up ? -1 : 1);
      if (to < 0 || to >= rows.length) return;
      onMove(rows[index].id, to);
      setFocus(to);
      return;
    }
    const target = up ? index - 1 : down ? index + 1 : event.key === "Home" ? 0 : event.key === "End" ? rows.length - 1 : null;
    if (target === null) return;
    event.preventDefault();
    focusRow(target);
  };
  const dropAt = (event: DragEvent, index: number) => {
    const box = event.currentTarget.getBoundingClientRect();
    return event.clientY > box.top + box.height / 2 ? index + 1 : index;
  };
  return (
    <div className="flex flex-col gap-1" data-tool-order>
      <ToggleButton icon={Group} label="Group by tool" pressed={tools.group} onPressedChange={onGroup} onReturnFocus={onReturnFocus} />
      <div ref={list} role="list" aria-label="Tool order" className="flex flex-col">
        {rows.map((row, index) => {
          const name = `T${row.number}, ${row.name}, ${row.text.split(" · ")[1] ?? ""}`;
          const kind = (KINDS.includes(row.kind) ? row.kind : "flat") as ToolKind;
          return (
            <div
              key={row.id}
              role="listitem"
              data-tool-row
              aria-label={name}
              title={name}
              tabIndex={editable ? (index === focus ? 0 : -1) : undefined}
              draggable={editable}
              onKeyDown={(event) => onKey(event, index)}
              onFocus={() => setFocus(index)}
              onDragStart={(event) => {
                dragged.current = row.id;
                event.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(event) => {
                if (dragged.current === null) return;
                event.preventDefault();
                setDrop(dropAt(event, index));
              }}
              onDragEnd={() => {
                dragged.current = null;
                setDrop(null);
              }}
              onDrop={(event) => {
                event.preventDefault();
                const id = dragged.current;
                const at = dropAt(event, index);
                dragged.current = null;
                setDrop(null);
                if (id === null) return;
                const from = rows.findIndex((r) => r.id === id);
                const to = at > from ? at - 1 : at;
                if (to !== from) onMove(id, to);
              }}
              className={`relative flex h-7 items-center gap-1.5 rounded-[5px] px-1 text-xs outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] ${editable ? "cursor-grab" : ""}`}
            >
              {drop === index ? <span aria-hidden className="absolute inset-x-0 top-0 h-0.5 bg-[var(--editor-accent)]" /> : null}
              {drop === rows.length && index === rows.length - 1 ? (
                <span aria-hidden className="absolute inset-x-0 bottom-0 h-0.5 bg-[var(--editor-accent)]" />
              ) : null}
              <span className="w-5 shrink-0 text-xs font-semibold tabular-nums text-[var(--toolbar-icon)]">T{row.number}</span>
              <span className="text-[var(--toolbar-icon)]">
                <CncToolGlyph kind={kind} />
              </span>
              {/* The tool's name stays whole; the count line gives way (`0161` UX 30.4). */}
              <span className="shrink-0 text-[var(--toolbar-icon)]">{row.name}</span>
              <span className="min-w-0 truncate text-[var(--panel-muted-fg)]" title={row.text.split(" · ")[1] ?? ""}>
                · {row.text.split(" · ")[1] ?? ""}
              </span>
            </div>
          );
        })}
      </div>
      {tools.stickOut === null ? null : (
        // `ux-notes.md` 21.2 (3): an information line, not a check.
        <p className="flex items-center gap-1 text-xs text-[var(--toolbar-icon)]" title={tools.stickOut} data-tool-stick-out>
          <span className="shrink-0 text-[var(--panel-muted-fg)]">
            <CncToolGlyph kind="flat" size={12} />
          </span>
          <span>{tools.stickOut}</span>
        </p>
      )}
    </div>
  );
}
