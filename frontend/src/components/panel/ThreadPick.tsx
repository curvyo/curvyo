import { ChevronDown, ChevronUp } from "lucide-react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { useEffect, useRef, useState } from "react";

import { ColourPicker } from "@/components/panel/ColourPicker";
import { EntryField } from "@/components/panel/EntryField";
import type { HsvTriple } from "@/hooks/useStylePanel";
import { hexOfRgb, rgbOfHex } from "@/lib/threadHex";

/** The colour converters of the picker (Rust's rounding). */
export interface ColourConverters {
  hsvOf: (rgb: number) => HsvTriple;
  rgbOf: (hue: number, saturation: number, value: number) => number;
}

/**
 * The thread pick of an embroidery row (`0160` ux-notes 5.3, UX unify 8): the `OutputPick` look
 * with "Thread" inside left and the 12 px swatch and hex at the right; a press unfolds the inline
 * `ColourPicker` and its hex field under it (no popup). A pick commits at its release, a hex at
 * Enter, each once and only when the colour changed (one step "Set thread colour"); Escape
 * closes it.
 */
export function ThreadPick({
  hex,
  colour,
  onCommit,
  onReturnFocus,
}: {
  /** The thread as "#RRGGBB". */
  hex: string;
  colour: ColourConverters;
  /** Commits "#RRGGBB": the field message, empty when it took. */
  onCommit: (hex: string) => string;
  onReturnFocus: () => void;
}) {
  const [open, setOpen] = useState(false);
  const committed = rgbOfHex(hex) ?? 0;
  // The colour a gesture shows before its release.
  const [shown, setShown] = useState<number | null>(null);
  const latest = useRef<number | null>(null);
  const endGesture = useRef<(() => void) | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const hexField = useRef<HTMLInputElement>(null);
  const [message, setMessage] = useState("");
  const rgb = shown ?? committed;

  const commit = (next: number) => {
    if (next !== committed) onCommit(hexOfRgb(next));
  };
  const finish = (keep: boolean) => {
    endGesture.current?.();
    endGesture.current = null;
    const next = latest.current;
    latest.current = null;
    setShown(null);
    if (keep && next !== null) commit(next);
  };
  useEffect(() => () => endGesture.current?.(), []);

  const preview = (hue: number, saturation: number, value: number) => {
    const next = colour.rgbOf(hue, saturation, value);
    latest.current = next;
    setShown(next);
    if (endGesture.current) return;
    // A colour area reports neither its release nor its key-up: the window does.
    const release = () => finish(true);
    const escape = (event: KeyboardEvent) => {
      if (event.key === "Escape") finish(false);
    };
    window.addEventListener("pointerup", release, true);
    window.addEventListener("keyup", release, true);
    window.addEventListener("blur", release);
    window.addEventListener("keydown", escape, true);
    endGesture.current = () => {
      window.removeEventListener("pointerup", release, true);
      window.removeEventListener("keyup", release, true);
      window.removeEventListener("blur", release);
      window.removeEventListener("keydown", escape, true);
    };
  };
  const Chevron = open ? ChevronUp : ChevronDown;
  const shownHex = hexOfRgb(rgb);
  return (
    <div
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape" && open) {
          event.stopPropagation();
          setOpen(false);
          button.current?.focus();
        }
      }}
    >
      <button
        ref={button}
        type="button"
        aria-expanded={open}
        aria-label={`Thread, ${shownHex}`}
        onClick={() => setOpen((was) => !was)}
        className="flex h-7 w-[228px] items-center gap-1.5 rounded-[5px] border border-[var(--field-border)] bg-white px-1.5 text-sm text-[var(--toolbar-icon)] outline-none hover:border-[var(--editor-accent)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
      >
        <span className="shrink-0 text-xs text-[var(--panel-muted-fg)]">Thread</span>
        <span className="flex min-w-0 flex-1 items-center justify-end gap-1.5 tabular-nums">
          <span aria-hidden className="size-3 shrink-0 rounded-[2px] border border-[var(--field-border)]" style={{ background: shownHex }} />
          {shownHex}
        </span>
        <Chevron {...SMALL_GLYPH} aria-hidden className="shrink-0" />
      </button>
      {open ? (
        <>
          <ColourPicker
            name="Thread"
            rgb={rgb}
            mixed={false}
            hsvOf={colour.hsvOf}
            rgbOf={colour.rgbOf}
            onPreview={preview}
            onSettle={() => finish(true)}
            onOpenEntry={() => hexField.current?.focus()}
            width={228}
          />
          <EntryField
            label="Thread, hex"
            prefix="Hex"
            shown={hex}
            mixed={false}
            width={228}
            align="left"
            inputRef={hexField}
            onSubmit={(typed) => {
              const next = rgbOfHex(typed);
              if (next === null) {
                setMessage("Enter a colour as #RRGGBB.");
                return "invalid:thread";
              }
              if (next === committed) return "unchanged";
              const error = onCommit(hexOfRgb(next));
              if (error === "") return "committed";
              setMessage(error);
              return "invalid:thread";
            }}
            messages={{ thread: message || "Enter a colour as #RRGGBB." }}
            onReturnFocus={onReturnFocus}
          />
        </>
      ) : null}
    </div>
  );
}
