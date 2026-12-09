import type { TooltipLines } from "@/lib/colourBlocksView";

/** A tooltip's text: the first line, then each further line muted (UX notes U24, U26, U30). */
export function TooltipText({ lines }: { lines: TooltipLines }) {
  return (
    <>
      <div>{lines.first}</div>
      {lines.muted.map((line) => (
        <div key={line} className="text-[var(--panel-muted-fg)]">
          {line}
        </div>
      ))}
    </>
  );
}
