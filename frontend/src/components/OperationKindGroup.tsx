import { RotateCcw } from "lucide-react";
import { Toggle } from "radix-ui";
import { useId } from "react";

import { ExpandButton } from "@/components/TextBar";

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
   * The expander of the group's second row (`specs/0160` criterion 55, `ux-notes.md` 20.2), the
   * last control of the group while some kind sits in row 2; `controls` is the row's id.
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

/** What the second row holds, for its names: "cut" kinds on a plotter page, else "stitch". */
function row2Word(kinds: readonly KindButton[]): "cut" | "stitch" {
  return kinds.some((k) => PLOTTER_ROW2.has(k.kind)) ? "cut" : "stitch";
}

/** The fills of the second row, its second line (`specs/0160` `ux-notes.md` 26.2, E54). */
const ROW2_FILLS = new Set(["guided", "meander", "circular", "gradient", "cross_stitch", "tartan"]);

/**
 * The Operation group's second row (`specs/0160` `ux-notes.md` 20.2, 26.2): the rarer stitch
 * kinds under a 1 px separator at the bottom of the pill, a group "More stitch kinds" in two lines
 * 4 px apart, the line kinds then the fills; absent from the DOM while closed.
 */
export function OperationKindRow2({ id, kinds, onPress }: { id: string; kinds: readonly KindButton[]; onPress: (kind: string, shift: boolean) => void }) {
  const rare = kinds.filter((k) => k.secondRow);
  const lines = [rare.filter((k) => !ROW2_FILLS.has(k.kind)), rare.filter((k) => ROW2_FILLS.has(k.kind))].filter((l) => l.length > 0);
  return (
    <div
      id={id}
      role="group"
      aria-label={`More ${row2Word(kinds)} kinds`}
      className="relative flex w-0 min-w-full flex-col gap-1 py-1 before:pointer-events-none before:absolute before:inset-x-0 before:top-0 before:h-px before:bg-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]"
    >
      {lines.map((line) => (
        <div key={line[0].kind} className="flex items-center gap-1">
          <KindButtons kinds={line} onPress={onPress} />
        </div>
      ))}
    </div>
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
  const hasRow2 = row2 !== undefined && first.length < kinds.length;
  return (
    <div
      role="group"
      aria-label="Operation"
      className="flex items-center gap-1 py-1"
      onKeyDown={(event) => {
        if (onLeaveGroup && leavesEnteredGroup(event.key, true)) {
          event.preventDefault();
          event.stopPropagation();
          onLeaveGroup();
        }
      }}
    >
      <KindButtons kinds={row2 ? first : kinds} onPress={onPress} />
      {hasRow2 ? (
        <ExpandButton
          open={row2.open}
          onToggle={row2.onToggle}
          controls={row2.controls}
          labels={{ closed: `More ${row2Word(kinds)} kinds`, open: `Fewer ${row2Word(kinds)} kinds` }}
          changed={null}
          onReturnFocus={onReturnFocus}
        />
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
