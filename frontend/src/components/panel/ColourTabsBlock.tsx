import { type ReactNode, useId, useState } from "react";

import { ColourModelFields } from "@/components/panel/ColourModelFields";
import { FileNoticeSlot } from "@/components/panel/FileNoticeSlot";
import { ColourTabs } from "@/components/panel/ColourTabs";
import { HistoryPane } from "@/components/panel/HistoryPane";
import { PalettePane } from "@/components/panel/PalettePane";
import type { ColourBlocksApi } from "@/hooks/useColourBlocks";
import type { ColourSide } from "@/lib/colourBlocksView";
import { type ColourTab, panelId, rememberTab, rememberedTab, tabId } from "@/lib/colourTabs";

interface ColourTabsBlockProps {
  side: ColourSide;
  /** "Stroke" or "Fill". */
  name: string;
  colour: ColourBlocksApi;
  /** The picker of `0017`, the Picker tab's content. */
  picker: ReactNode;
  onReturnFocus: () => void;
}

/** The tab strip and the 224 px content area under a Color row (`specs/0022-color-management`
 * criteria 1 to 3, UX notes U1): the same height in all three tabs, an instant switch, the tab kept
 * per block until the app is closed. */
export function ColourTabsBlock({ side, name, colour, picker, onReturnFocus }: ColourTabsBlockProps) {
  const idBase = useId();
  const [tab, setTab] = useState<ColourTab>(() => rememberedTab(side));
  const change = (next: ColourTab) => {
    rememberTab(side, next);
    setTab(next);
  };
  return (
    <>
      <ColourTabs name={name} idBase={idBase} tab={tab} onChange={change} onReturnFocus={onReturnFocus} />
      <div
        role="tabpanel"
        id={panelId(idBase, tab)}
        aria-labelledby={tabId(idBase, tab)}
        data-colour-panel={tab}
        className="relative shrink-0"
        style={{ height: 224 }}
      >
        {tab === "picker" ? (
          <div className="flex flex-col gap-2">
            {picker}
            <ColourModelFields side={side} name={name} colour={colour} onReturnFocus={onReturnFocus} />
            <FileNoticeSlot side={side} colour={colour} />
          </div>
        ) : null}
        {tab === "palette" ? <PalettePane side={side} colour={colour} onReturnFocus={onReturnFocus} /> : null}
        {tab === "history" ? <HistoryPane side={side} colour={colour} onReturnFocus={onReturnFocus} /> : null}
      </div>
    </>
  );
}
