import { FIELD_FRAME, GLYPH as LOOKS_GLYPH } from "@/components/ui/looks";

/** The 28 px (36 px coarse) symbol button of the Machine block and the field frame (`docs/design-system.md`). */
export const ICON_BUTTON =
  "inline-flex h-7 w-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9";

/** The armed symbol button of every other armed press of the block: filled `--destructive`. */
export const ARMED_DESTRUCTIVE_BUTTON = ICON_BUTTON.replace(
  "hover:bg-[var(--editor-accent-hover)]",
  "bg-[var(--destructive)] text-white",
);

export const FIELD = FIELD_FRAME;

/** A 16 px Lucide glyph at 1.5 px absolute stroke (`docs/design-system.md`). */
export const GLYPH = { ...LOOKS_GLYPH, "aria-hidden": true } as const;

/** The 12 px glyph before a state line. */
export const SMALL = { size: 12, strokeWidth: 1.5, absoluteStrokeWidth: true, "aria-hidden": true } as const;

/** One read-only line of a built-in's compact body: label left, value right, 12 px. */
export const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";
