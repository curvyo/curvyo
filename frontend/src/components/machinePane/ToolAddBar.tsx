// The "+ Tool" bar of the Tools tab (`specs/cac8` slice 4, `ux-notes.md` 11.6).
import { Plus } from "lucide-react";

import { InlinePickList } from "@/components/InlinePickList";
import { Button } from "@/components/ui/button";
import { CncToolGlyph, type ToolKind } from "@/components/workbench/cncTabParts";
import { addRows, type ToolsView } from "@/lib/machineToolTable";

const glyph = (kind: ToolKind) => () => <CncToolGlyph kind={kind} />;
const GLYPHS: Record<ToolKind, () => React.JSX.Element> = {
  flat: glyph("flat"),
  ball: glyph("ball"),
  v_bit: glyph("v_bit"),
  drill: glyph("drill"),
};

/** The "+ Tool" button with its list under the bar (`ux-notes.md` 11.6). */
export function AddBar({
  view,
  adding,
  onPick,
  children,
}: {
  view: ToolsView;
  adding: boolean;
  onPick: (id: string) => void;
  children: React.ReactNode;
}) {
  const bar =
    "flex h-11 w-full shrink-0 items-center gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2";
  const add = view.add;
  if (add === null) return <div className={bar}>{children}</div>;
  if (add.greyed !== null) {
    return (
      <div className={bar}>
        <Button
          size="bar"
          icon={Plus}
          aria-label="Add tool"
          aria-disabled
          aria-description={add.greyed}
          tooltip={add.greyed}
        >
          Tool
        </Button>
        {children}
      </div>
    );
  }
  return (
    <InlinePickList
      label="Add tool"
      listLabel="Tools to add"
      className=""
      closeOnOutside
      busy={adding}
      rows={addRows(add.library, add.blank).map((r) => ({
        ...r,
        icon: add.library.some((t) => `lib:${t.id}` === r.id)
          ? GLYPHS[
              add.library.find((t) => `lib:${t.id}` === r.id)?.kind ?? "flat"
            ]
          : undefined,
      }))}
      onPick={onPick}
      listClassName="mx-2 max-h-[320px] max-w-[320px] overflow-y-auto rounded-[5px] p-1"
      renderTrigger={(trigger) => (
        <div className={bar}>
          <Button
            size="bar"
            icon={Plus}
            busy={adding}
            aria-label="Add tool"
            aria-expanded={trigger.open}
            aria-controls={trigger.controls}
            ref={trigger.buttonRef}
            onClick={trigger.press}
            onKeyDown={trigger.onKeyDown}
          >
            Tool
          </Button>
          {children}
        </div>
      )}
    />
  );
}
