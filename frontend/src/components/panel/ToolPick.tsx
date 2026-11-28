import { Drill } from "lucide-react";
import { useRef } from "react";

import { OutputPick } from "@/components/panel/OutputPick";

/**
 * The Tool pick of a CNC row (`0161` ux-notes 6.3, UX unify 8): the Material pick look (full
 * width x 28, the CNC glyph, the tool's name at the right, an inline list of the page's tools),
 * shown with one tool too. A pick is one step "Use tool". The glyph is Add page's CNC symbol
 * (Proposal: there is no end mill glyph).
 */
export function ToolPick({
  tools,
  value,
  onPick,
  onReturnFocus,
}: {
  tools: readonly { id: string; name: string; line2: string }[];
  /** The picked tool's id. */
  value: string;
  onPick: (id: string) => void;
  onReturnFocus: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  return (
    <div className="w-[228px]">
      <OutputPick
        label="Tool"
        Icon={Drill}
        value={value}
        valueText={tools.find((t) => t.id === value)?.name ?? ""}
        options={tools.map((t) => ({ id: t.id, name: t.name, pickable: true, note: t.line2 || null }))}
        buttonRef={button}
        openRequest={0}
        onPick={onPick}
        onReturnFocus={onReturnFocus}
        dataName="data-tool-pick"
      />
    </div>
  );
}
