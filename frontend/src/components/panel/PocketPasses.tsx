import { type ReactNode, useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronRight, Plus, RotateCcw } from "lucide-react";

import { RowTrash } from "@/components/panel/FontTreeRows";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { ToolPick } from "@/components/panel/ToolPick";
import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { CncToolGlyph, type ToolKind } from "@/components/workbench/cncTabParts";
import type { PocketPass } from "@/lib/pocketPasses";

const KINDS = [
  { id: "clear", label: "Clear", tooltip: "Clear", content: "Clear" },
  { id: "edge", label: "Edge radius", tooltip: "Edge radius", content: "Edge radius" },
];
const TOOL_KINDS: readonly string[] = ["flat", "ball", "v_bit", "drill"];
const MUTED = "text-[12px] text-[var(--panel-muted-fg)]";

export interface PocketPassesProps {
  passes: PocketPass[];
  /** Sends a pass edit: `pass_add`, `pass_delete`, `pass_move` or `pass.<index>.<field>`. */
  onEdit: (field: string, text: string) => string;
  onReturnFocus: () => void;
  /**
   * A Clear pass's fields (`0161` 30.3: Offset, Depth, Clearing and its fields, Leave), each
   * committing through `edit`; `depth` goes after the Offset.
   */
  clearFields: (values: Record<string, unknown>, edit: (key: string, text: string) => string, depth: ReactNode) => ReactNode;
  /** A number field of a pass committing through `edit`, with the typed line under it. */
  passField: (key: "depth_mm" | "step_down_mm" | "feed_mm_min" | "plunge_mm_min", values: Record<string, unknown>, edit: (key: string, text: string) => string) => ReactNode;
}

/**
 * The list of a Pocket's passes (`0161` UX 30.2, the `0160` 26.7 Sett list pattern): 28 px rows
 * with the fold chevron, the tool kind's glyph, the name (F2 or a double click renames it), the
 * detail and the armed trash; Alt+Up / Alt+Down or a drag moves a pass; + Pass copies the last.
 * An unfolded pass shows its kind strip, its tool and its fields (UX 30.3).
 */
export function PocketPasses({ passes, onEdit, onReturnFocus, clearFields, passField }: PocketPassesProps) {
  // Open state per session; a new pass opens (UX 30.2).
  const [open, setOpen] = useState<Set<number>>(() => new Set([passes.length - 1]));
  const [armed, setArmed] = useState<number | null>(null);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [drop, setDrop] = useState<number | null>(null);
  const dragged = useRef<number | null>(null);
  const count = useRef(passes.length);
  useEffect(() => {
    if (passes.length > count.current) setOpen((o) => new Set(o).add(passes.length - 1));
    count.current = passes.length;
  }, [passes.length]);
  const toggle = (index: number) =>
    setOpen((o) => {
      const next = new Set(o);
      if (!next.delete(index)) next.add(index);
      return next;
    });
  const move = (from: number, to: number) => {
    if (to < 0 || to >= passes.length || to === from) return;
    onEdit("pass_move", `${from}:${to}`);
  };
  return (
    <div className="flex flex-col gap-1">
      <p className="text-[11px] font-semibold text-[var(--panel-muted-fg)]">Passes</p>
      <div role="list" aria-label="Passes" className="flex flex-col gap-1">
        {passes.map((pass) => {
          const at = pass.index;
          const edit = (key: string, text: string) => onEdit(`pass.${at}.${key}`, text);
          const isOpen = open.has(at);
          const kind = (TOOL_KINDS.includes(pass.toolKind) ? pass.toolKind : "flat") as ToolKind;
          const typed = pass.numbers.stepDownTyped === true || pass.numbers.feedTyped === true || pass.numbers.plungeTyped === true;
          return (
            <div
              key={at}
              role="listitem"
              aria-label={pass.name}
              className={`relative flex flex-col gap-2 rounded-[5px] ${armed === at ? "bg-[var(--destructive-soft)]" : ""}`}
              onKeyDown={(event) => {
                if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
                  event.preventDefault();
                  move(at, event.key === "ArrowUp" ? at - 1 : at + 1);
                }
              }}
              onDragOver={(event) => {
                if (dragged.current === null) return;
                event.preventDefault();
                setDrop(at);
              }}
              onDrop={(event) => {
                event.preventDefault();
                const from = dragged.current;
                dragged.current = null;
                setDrop(null);
                if (from !== null) move(from, at);
              }}
            >
              {drop === at ? <span aria-hidden className="absolute inset-x-0 top-0 h-0.5 bg-[var(--editor-accent)]" /> : null}
              <div
                className="flex h-7 cursor-grab items-center gap-1"
                draggable={renaming !== at}
                onDragStart={(event) => {
                  dragged.current = at;
                  event.dataTransfer.effectAllowed = "move";
                }}
                onDragEnd={() => {
                  dragged.current = null;
                  setDrop(null);
                }}
              >
                <button
                  type="button"
                  aria-expanded={isOpen}
                  aria-label={isOpen ? `Fold ${pass.name}` : `Unfold ${pass.name}`}
                  onClick={() => toggle(at)}
                  onKeyDown={(event) => {
                    if (event.key === "F2") {
                      event.preventDefault();
                      setRenaming(at);
                    }
                  }}
                  className="flex h-7 w-6 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
                >
                  {isOpen ? <ChevronDown {...GLYPH} aria-hidden /> : <ChevronRight {...GLYPH} aria-hidden />}
                </button>
                <span className="text-[var(--toolbar-icon)]">
                  <CncToolGlyph kind={kind} />
                </span>
                {renaming === at ? (
                  <RenameField
                    name={pass.name}
                    onDone={(name) => {
                      setRenaming(null);
                      if (name !== null && name !== pass.name) edit("name", name);
                    }}
                  />
                ) : (
                  <span className="min-w-0 truncate text-[14px] text-[var(--toolbar-icon)]" onDoubleClick={() => setRenaming(at)}>
                    {pass.name}
                  </span>
                )}
                <span className={`min-w-0 flex-1 truncate ${MUTED}`} title={pass.detail}>
                  {pass.detail}
                </span>
                {passes.length > 1 ? (
                  <RowTrash
                    target={`pass-${at}`}
                    armed={armed === at}
                    label={armed === at ? `Press again to delete pass ${pass.name}.` : `Delete pass ${pass.name}`}
                    tip={armed === at ? `Press again to delete pass ${pass.name}.` : "Delete"}
                    onPress={() => {
                      if (armed === at) {
                        setArmed(null);
                        onEdit("pass_delete", String(at));
                      } else {
                        setArmed(at);
                      }
                    }}
                  />
                ) : null}
              </div>
              {isOpen ? (
                <div className="flex flex-col gap-2">
                  <PresetStrip label="Pass kind" cells={KINDS} value={pass.kind} onPress={(id) => edit("kind", id)} onReturnFocus={onReturnFocus} width="w-[228px]" />
                  <ToolPick tools={pass.tools} value={pass.tool} onPick={(id) => edit("tool", id)} onReturnFocus={onReturnFocus} />
                  {pass.kind === "edge" ? (
                    pass.edgeLine === null ? null : (
                      <div className="flex flex-col">
                        <p className={MUTED}>{pass.edgeLine}</p>
                        <p className={MUTED}>{pass.edgeDepth}</p>
                      </div>
                    )
                  ) : (
                    clearFields(pass.numbers, edit, pass.depthOwn ? passField("depth_mm", { ...pass.numbers, maxDepth: pass.maxDepth }, edit) : null)
                  )}
                  {passField("step_down_mm", pass.numbers, edit)}
                  {passField("feed_mm_min", pass.numbers, edit)}
                  {passField("plunge_mm_min", pass.numbers, edit)}
                  {typed ? (
                    <Button icon={RotateCcw} className="w-fit" onClick={() => edit("reset_to_tool", "")}>
                      Reset to tool
                    </Button>
                  ) : null}
                </div>
              ) : null}
            </div>
          );
        })}
      </div>
      <Button icon={Plus} className="w-[228px]" onClick={() => onEdit("pass_add", "")}>
        Pass
      </Button>
    </div>
  );
}

/** The inline rename of a pass (UX 30.2): focused when it opens; Enter or leaving keeps the
 * name, Escape keeps the old one (`null`). */
function RenameField({ name, onDone }: { name: string; onDone: (name: string | null) => void }) {
  const input = useRef<HTMLInputElement>(null);
  const cancelled = useRef(false);
  useEffect(() => {
    input.current?.focus();
    input.current?.select();
  }, []);
  return (
    <input
      ref={input}
      aria-label="Pass name"
      defaultValue={name}
      maxLength={40}
      className="h-6 min-w-0 flex-1 rounded-[5px] border border-[var(--field-border)] bg-transparent px-1 text-[14px]"
      onBlur={(event) => {
        const typed = event.currentTarget.value.trim();
        onDone(cancelled.current || typed === "" ? null : typed);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
        if (event.key === "Escape") {
          cancelled.current = true;
          event.currentTarget.blur();
        }
      }}
    />
  );
}
