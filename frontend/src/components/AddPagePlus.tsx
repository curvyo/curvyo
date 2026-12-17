import { Plus } from "lucide-react";
import { createElement, useEffect, useRef, useState } from "react";
import { DropdownMenu } from "radix-ui";

import { Tooltip } from "@/components/ui/tooltip";
import {
  type AddPageSlot,
  machineOfKind,
  pickerTarget,
  plusBox,
  plusGlyph,
  firstKind,
} from "@/lib/addPagePlus";
import { storeKind, storedKind } from "@/components/panel/AddPageGroup";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import { glyphOf } from "@/workbenches/iconNames";
import type { PageKindEntry } from "@/workbenches/registry";

/** What the plus needs of the Add page panel: the same kinds and machine lists its group uses. */
export interface AddPageSource {
  kinds: PageKindEntry[];
  profilesOf: (kind: string) => MachineProfileRow[];
  /** Adds a page of `kind` with the machine `profile` (empty for none). */
  onAdd: (kind: string, profile: string) => void;
}

const NAME = "Add page";
const ITEM =
  "flex h-7 items-center gap-2 rounded-[5px] px-2 text-sm outline-none data-highlighted:bg-muted pointer-coarse:h-9";

/**
 * The plus at the next page's place (`specs/7v46-add-page-plus`, UX notes §2, §3): a screen-sized
 * button centred in the Add page slot that opens a menu of the page kinds. A pick adds through
 * the panel's own command and stores the kind as the panel's group does. Not drawn when the slot
 * is out of view or too small (`plusBox`); the picker closes then and when another page becomes
 * active.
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
  /** The active page: another one becoming active closes the picker. */
  activeId: string;
  source: AddPageSource;
}) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const coarse = typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true;
  const box = plusBox(slot, coarse, view, before);
  const shown = box !== null;
  // Another page becoming active, or the plus not being drawn, closes the picker.
  const [seen, setSeen] = useState(activeId);
  if (seen !== activeId || (!shown && open)) {
    setSeen(activeId);
    setOpen(false);
  }
  const first = firstKind(source.kinds, storedKind());
  useEffect(() => {
    if (!open) return;
    // The remembered kind is focused first, for pointer and keyboard alike (after Radix's own focus).
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() =>
        document.querySelector<HTMLElement>(`[data-add-page-menu] [data-kind="${CSS.escape(first)}"]`)?.focus(),
      );
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, [open, first]);
  if (box === null) return null;
  const pick = (kind: PageKindEntry) => {
    storeKind(kind.id);
    setOpen(false);
    source.onAdd(kind.id, machineOfKind(kind, source.profilesOf)?.id ?? "");
  };
  return (
    <DropdownMenu.Root open={open} onOpenChange={setOpen} modal={false}>
      <Tooltip side="bottom" content={NAME}>
        <DropdownMenu.Trigger asChild>
          <button
            ref={trigger}
            type="button"
            data-add-page-plus=""
            aria-label={NAME}
            aria-haspopup="menu"
            aria-expanded={open}
            // A press on the plus never reaches the canvas tools (criterion 5).
            onPointerDown={(event) => event.stopPropagation()}
            onContextMenu={(event) => event.preventDefault()}
            className={`pointer-events-auto absolute flex cursor-pointer items-center justify-center rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] outline-none focus-visible:ring-2 focus-visible:ring-offset-2 focus-visible:ring-[var(--editor-accent)] ${
              open
                ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
                : "bg-[var(--toolbar-bg)] text-[var(--toolbar-icon)] hover:bg-[var(--editor-accent-hover)]"
            }`}
            style={{ left: box.left, top: box.top, width: box.size, height: box.size }}
          >
            <Plus size={plusGlyph(box.size)} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </button>
        </DropdownMenu.Trigger>
      </Tooltip>
      <DropdownMenu.Portal>
        <DropdownMenu.Content
          side="right"
          align="start"
          sideOffset={4}
          collisionPadding={8}
          updatePositionStrategy="always"
          data-add-page-menu=""
          aria-label={NAME}
          className="z-50 min-w-40 max-w-[280px] rounded-[8px] bg-popover p-1 text-popover-foreground ring-1 ring-foreground/10"
          onCloseAutoFocus={(event: Event) => {
            event.preventDefault();
            trigger.current?.focus();
          }}
          onKeyDown={(event) => {
            const items = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="menuitem"]')];
            const target = pickerTarget(event.key, event.shiftKey, items.indexOf(document.activeElement as HTMLElement), items.length);
            if (target === null || event.key.startsWith("Arrow")) return;
            event.preventDefault();
            items[target]?.focus();
          }}
        >
          {source.kinds.map((kind) => {
            const machine = machineOfKind(kind, source.profilesOf);
            return (
              <DropdownMenu.Item key={kind.id} data-kind={kind.id} onSelect={() => pick(kind)} className={ITEM}>
                {createElement(glyphOf(kind.icon), { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true, "aria-hidden": true })}
                <span>{kind.label}</span>
                {machine && (
                  <span className="ml-6 min-w-0 flex-1 truncate text-right text-xs text-[var(--panel-muted-fg)]">
                    {machine.name}
                  </span>
                )}
              </DropdownMenu.Item>
            );
          })}
        </DropdownMenu.Content>
      </DropdownMenu.Portal>
    </DropdownMenu.Root>
  );
}
