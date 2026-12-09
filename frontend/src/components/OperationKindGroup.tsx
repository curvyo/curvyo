import { ChevronsLeft, ChevronsRight, RotateCcw } from "lucide-react";
import { Toggle } from "radix-ui";
import { useId, useLayoutEffect, useMemo, useRef } from "react";

import { OperationGlyph, TabsGlyph } from "@/components/panel/OperationGlyphs";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { kindButtonName, leavesEnteredGroup } from "@/lib/kindButtons";
import type { KindButton } from "@/lib/operationsView";

interface OperationKindGroupProps {
  /** The five buttons in bar order, as the session lists them. */
  kinds: readonly KindButton[];
  /** A press; `shift` creates a new operation instead of filling the last one. */
  onPress: (kind: string, shift: boolean) => void;
  /** Escape on a button inside an entered group: leave it. Absent outside a group. */
  onLeaveGroup?: () => void;
  /**
   * The Tabs toggle after the kinds (`specs/0139` `ux-notes.md` 4.2); absent while hidden. On a
   * CNC page `onBack` returns the selected items' own tabs to the operation's (`specs/0161`
   * criterion 51), shown only while they have own tabs.
   */
  tabs?: { on: boolean; onToggle: (on: boolean) => void; onBack?: () => void };
  /**
   * The ">>" / "<<" expander of the rarer kinds (`specs/0160` criteria 195 to 197, `ux-notes.md`
   * 31), the last control of the kinds while some kind is rarer; `controls` is the id of the
   * extra kinds' group.
   */
  row2?: { open: boolean; onToggle: (byKeyboard: boolean) => void; controls: string };
  /** Returns the keyboard focus to the canvas after a mouse press of the expander. */
  onReturnFocus?: () => void;
}

const KIND_BUTTON_CLASS =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)]";

/** The kind buttons of `kinds`: name and tooltip the kind word, the description for assistive
 * technology, Shift creates a new operation. */
function KindButtons({ kinds, onPress }: { kinds: readonly KindButton[]; onPress: (kind: string, shift: boolean) => void }) {
  const id = useId();
  return kinds.map((button) => {
    const name = kindButtonName(button.kind);
    return (
      <Tooltip key={button.kind} side="bottom" offset={6} content={name}>
        <button
          type="button"
          aria-label={name}
          aria-describedby={`${id}-${button.kind}`}
          onClick={(event) => onPress(button.kind, event.shiftKey)}
          className={KIND_BUTTON_CLASS}
        >
          <OperationGlyph kind={button.kind} />
          <span id={`${id}-${button.kind}`} className="sr-only">
            {button.description}
          </span>
        </button>
      </Tooltip>
    );
  });
}

/** The plotter's kinds of the second row (UX review 2026-12 P2 20). */
const PLOTTER_ROW2 = new Set(["wavy", "perforate", "deboss", "engrave_line", "foil"]);

/** The CNC kinds of the second row (`specs/bn46` BN1). */
const MILL_ROW2 = new Set(["face", "bore", "chamfer", "dogbone"]);

/** What the extra kinds are called in the expander's names: "cut" on a plotter page, "mill" on a CNC
 * page, else "stitch". */
function row2Word(kinds: readonly KindButton[]): "cut" | "stitch" | "mill" {
  if (kinds.some((k) => PLOTTER_ROW2.has(k.kind))) return "cut";
  return kinds.some((k) => k.secondRow && MILL_ROW2.has(k.kind)) ? "mill" : "stitch";
}

/**
 * The ">>" / "<<" button (`specs/0160` `ux-notes.md` 31.1): `ChevronsRight` while the rarer kinds
 * are hidden, `ChevronsLeft` after them while they show. A keyboard press keeps the focus on the
 * button in its new place; a mouse press returns it to the canvas.
 */
function KindsExpander({
  word,
  row2,
  byKeyboard,
  onReturnFocus,
}: {
  word: "cut" | "stitch" | "mill";
  row2: { open: boolean; onToggle: (byKeyboard: boolean) => void; controls: string };
  /** The group's memory of a keyboard press: `mark` on the press, `take` once by the button drawn
   * in its new place. */
  byKeyboard: { mark: () => void; take: () => boolean };
  onReturnFocus: () => void;
}) {
  const ref = useRef<HTMLButtonElement>(null);
  // The button is drawn in another place once the kinds open (a new element), so a keyboard
  // press puts the focus back on it.
  useLayoutEffect(() => {
    if (byKeyboard.take()) {
      ref.current?.focus();
    }
  }, [row2.open, byKeyboard]);
  const label = row2.open ? `Fewer ${word} kinds` : `More ${word} kinds`;
  const Glyph = row2.open ? ChevronsLeft : ChevronsRight;
  return (
    <Tooltip side="bottom" offset={6} content={label}>
      <button
        ref={ref}
        type="button"
        aria-label={label}
        aria-expanded={row2.open}
        aria-controls={row2.controls}
        onClick={(event) => {
          const keyboard = event.detail === 0;
          if (keyboard) {
            byKeyboard.mark();
          }
          row2.onToggle(keyboard);
          if (!keyboard) {
            onReturnFocus();
          }
        }}
        className={KIND_BUTTON_CLASS}
      >
        <Glyph {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}

/**
 * The Operation group of the Select bar (`specs/0111-laser-operation-tools` `ux-notes.md` 3):
 * five 28 px glyph buttons, name and tooltip the kind word and nothing else (no tip text), the
 * description "Assigns to Engrave 1" or "Creates Cut 1" for assistive technology. Not toggles; a
 * Shift press (Shift+Enter, Shift+Space too) creates a new operation. The focus stays on the
 * pressed button, so Escape there leaves an entered group through `onLeaveGroup`.
 */
export function OperationKindGroup({ kinds, onPress, onLeaveGroup, tabs, row2, onReturnFocus = () => undefined }: OperationKindGroupProps) {
  const first = kinds.filter((k) => !k.secondRow);
  const extra = kinds.filter((k) => k.secondRow);
  const hasRow2 = row2 !== undefined && extra.length > 0;
  const open = hasRow2 && row2.open;
  const word = row2Word(kinds);
  const pressed = useRef(false);
  const byKeyboard = useMemo(
    () => ({
      mark: () => {
        pressed.current = true;
      },
      take: () => {
        const was = pressed.current;
        pressed.current = false;
        return was;
      },
    }),
    [],
  );
  return (
    <div
      role="group"
      aria-label="Operation"
      className="flex min-w-0 max-w-full flex-wrap items-center gap-x-1 gap-y-2 py-1"
      onKeyDown={(event) => {
        if (onLeaveGroup && leavesEnteredGroup(event.key, true)) {
          event.preventDefault();
          event.stopPropagation();
          onLeaveGroup();
        }
      }}
    >
      <KindButtons kinds={hasRow2 ? first : kinds} onPress={onPress} />
      {hasRow2 ? (
        <>
          {/* The extra kinds follow in the same line, right beside the button; "<<" is kept with
              the last of them, so it never stands alone on a wrapped line (UX 31.2). */}
          {open ? (
            <div id={row2.controls} role="group" aria-label={`More ${word} kinds`} className="contents">
              <KindButtons kinds={extra.slice(0, -1)} onPress={onPress} />
              <span className="flex items-center gap-1">
                <KindButtons kinds={extra.slice(-1)} onPress={onPress} />
                <KindsExpander word={word} row2={row2} byKeyboard={byKeyboard} onReturnFocus={onReturnFocus} />
              </span>
            </div>
          ) : (
            <KindsExpander word={word} row2={row2} byKeyboard={byKeyboard} onReturnFocus={onReturnFocus} />
          )}
        </>
      ) : null}
      {tabs ? (
        <Tooltip side="bottom" offset={6} content="Tabs">
          <Toggle.Root
            pressed={tabs.on}
            onPressedChange={tabs.onToggle}
            aria-label="Tabs"
            className="ml-1 flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)] aria-pressed:bg-[var(--toolbar-icon-active-bg)] aria-pressed:text-[var(--toolbar-icon-active-fg)] aria-pressed:hover:bg-[var(--toolbar-icon-active-bg)]"
          >
            <TabsGlyph pressed={tabs.on} />
          </Toggle.Root>
        </Tooltip>
      ) : null}
      {tabs?.onBack ? (
        <Tooltip side="bottom" offset={6} content="Operation's tabs">
          <button
            type="button"
            aria-label="Operation's tabs"
            onClick={tabs.onBack}
            className="flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)]"
          >
            <RotateCcw {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      ) : null}
    </div>
  );
}
