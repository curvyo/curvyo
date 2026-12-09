import { Pipette, Spool } from "lucide-react";
import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";

import { EntryField } from "@/components/panel/EntryField";
import { OldCurrentPair } from "@/components/panel/OldCurrentPair";
import { Swatch } from "@/components/panel/Swatch";
import { Tooltip } from "@/components/ui/tooltip";

const HEX_MESSAGES = { hex: "Enter 3, 4, 6 or 8 hex digits" } as const;
const RGB_MESSAGES = { hex: "Enter 3 or 6 hex digits" } as const;

interface ColourBlockProps {
  /** "Stroke", "Fill" or "Background": prefixes the accessible names. */
  name: string;
  rgb: number;
  hex: string;
  /** The edited objects differ in colour or alpha. */
  hexMixed: boolean;
  /** Opacity percent, for the swatch. */
  opacity: number;
  /** The eyedropper is picking for this colour. */
  picking: boolean;
  /** The eyedropper button. */
  onPick: () => void;
  /** Enter or Tab in the hex field: `"committed"`, `"unchanged"` or `"invalid:hex"`. */
  onSubmitHex: (text: string) => string;
  onReturnFocus: () => void;
  /** The hex field's input: the picker's double-click moves the focus there. */
  hexRef?: React.Ref<HTMLInputElement>;
  /** The colour has no alpha (a generator's colour row): the field reads `#RRGGBB`. Default true. */
  alpha?: boolean;
  /** Stroke and Fill: the old and current pair replaces the swatch and the hex field gives up
   * 28 px (`specs/0022-color-management` criterion 4). */
  pair?: {
    old: string | null;
    oldMixed: boolean;
    current: string | null;
    currentMixed: boolean;
    differs: boolean;
    oldThread?: string;
    onRestore: () => void;
  };
  /** The thread words of the paint ("Thread: Madeira Polyneon 1147, Cardinal", "Threads differ"),
   * `""` for none (`specs/0022-color-management` R9, UX notes U30). */
  threadText?: string;
}

/**
 * The Color row of one paint (`specs/0017-style-panel-rework` criteria 11 to
 * 16, 22): the swatch, which only shows the colour at its alpha, the
 * eyedropper button and the hex field as `#RRGGBBAA`. A typed 3, 4, 6 or 8 digit form is read by Rust and shown
 * back in the canonical form.
 */
export function ColourBlock({
  name,
  rgb,
  hex,
  hexMixed,
  opacity,
  picking,
  onPick,
  onSubmitHex,
  onReturnFocus,
  hexRef,
  alpha = true,
  pair,
  threadText = "",
}: ColourBlockProps) {
  return (
    <div className="flex h-7 items-center gap-1">
      {pair ? (
        <OldCurrentPair
          name={name}
          old={{ hex: pair.old, mixed: pair.oldMixed }}
          current={{ hex: pair.current, mixed: pair.currentMixed }}
          differs={pair.differs}
          oldThread={pair.oldThread}
          onRestore={pair.onRestore}
          onReturnFocus={onReturnFocus}
        />
      ) : (
        <Swatch rgb={rgb} opacity={opacity} mixed={hexMixed} />
      )}
      <Tooltip side="left" content="Pick a color from the drawing (Esc cancels)">
        <button
          type="button"
          data-eyedropper=""
          aria-label={`Pick ${name.toLowerCase()} color from the drawing`}
          aria-pressed={picking}
          onClick={(event) => {
            onPick();
            // `detail` is 0 for keyboard activation, 1 or more for a click. A
            // click goes on to the canvas, where the pick happens.
            if (event.detail > 0) {
              onReturnFocus();
            }
          }}
          className="flex size-7 shrink-0 items-center justify-center rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-pressed:border-transparent aria-pressed:!bg-[var(--toolbar-icon-active-bg)] aria-pressed:!text-[var(--toolbar-icon-active-fg)]"
        >
          <Pipette {...GLYPH} aria-hidden />
        </button>
      </Tooltip>
      <Tooltip side="left" content={threadText}>
        <span className="relative flex">
      <EntryField
        description={threadText === "" ? undefined : threadText}
        label={`${name} color hex (${alpha ? "RRGGBBAA" : "RRGGBB"})`}
        shown={hex}
        mixed={hexMixed}
        width={pair ? 152 : 176}
        align="left"
        onSubmit={onSubmitHex}
        messages={alpha ? HEX_MESSAGES : RGB_MESSAGES}
        onReturnFocus={onReturnFocus}
        inputRef={hexRef}
      />
      {threadText === "" ? null : (
        <Spool
          {...SMALL_GLYPH}
          aria-hidden
          data-thread-glyph=""
          className="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 text-[var(--panel-muted-fg)]"
        />
      )}
        </span>
      </Tooltip>
    </div>
  );
}
