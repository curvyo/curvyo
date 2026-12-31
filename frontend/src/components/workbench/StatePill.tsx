/**
 * A state or due pill (`specs/0177` ux-notes 2.4): 16 px high, round ends, in the neutral or the
 * failure look. The word carries the state, never colour alone; `full` says it in the tooltip
 * when the word leaves something out.
 */
export function StatePill({ text, failure, full }: { text: string; failure: boolean; full?: string }) {
  return (
    <span
      title={full}
      data-state-pill={failure ? "failure" : "neutral"}
      className={`inline-flex h-4 shrink-0 items-center rounded-full px-1.5 text-[11px] font-semibold ${
        failure
          ? "bg-[var(--destructive)] text-white"
          : "border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] text-[var(--toolbar-icon)]"
      }`}
    >
      {text}
    </span>
  );
}
