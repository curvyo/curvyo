// The look of the cloud admin page's tables and sections (`specs/yccg-cloud/ux-notes.md` 15.7):
// real tables, 32 px rows (40 coarse), 12 px text, numbers right-aligned, a frame that scrolls
// sideways under 720 px so the page never does.

/** The scrolling frame of a table. */
export const FRAME = "max-w-full overflow-x-auto rounded-[5px] border border-[var(--field-border)]";
export const TABLE = "w-full border-collapse text-xs text-[var(--toolbar-icon)]";
export const TH = "h-8 border-b border-[var(--field-border)] px-2 text-left font-semibold whitespace-nowrap pointer-coarse:h-10";
export const TD =
  "h-8 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_15%,transparent)] px-2 whitespace-nowrap pointer-coarse:h-10";
export const NUM = "text-right tabular-nums";
export const MONO = "font-mono";
/** The inline form frame of a row's details and of a confirm (`docs/ui-elements.md` §0). */
export const FORM_BOX =
  "flex flex-col gap-2 rounded-[8px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2";
export const SECTION = "flex flex-col gap-2";
export const HEADING = "text-sm font-semibold text-[var(--toolbar-icon)]";
export const MUTED = "text-xs text-[var(--panel-muted-fg)]";
