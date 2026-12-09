import { useEffect } from "react";

import { ActionNotice } from "@/components/ui/notice";
import type { ColourBlocksApi } from "@/hooks/useColourBlocks";
import type { ColourSide } from "@/lib/colourBlocksView";

/**
 * The notice slot of a colour block's file actions (`specs/0022-color-management` criteria 31, 35,
 * 37, UX notes U16 to U18): the import report, a refusal or the export notice, 4 px under the
 * control row, only in the block whose button was pressed. The visible text is `aria-hidden`; the
 * full sentences go into a status paragraph that stays mounted. It clears on the next press or key
 * anywhere and when the Palette tab is left.
 */
export function FileNoticeSlot({ side, colour }: { side: ColourSide; colour: ColourBlocksApi }) {
  const mine = colour.fileNotice?.side === side ? colour.fileNotice.notice : null;
  const { clearFileNotice } = colour;
  useEffect(() => {
    if (mine === null) {
      return undefined;
    }
    // The press that started the file action is over by the time its notice shows.
    window.addEventListener("pointerdown", clearFileNotice, true);
    window.addEventListener("keydown", clearFileNotice, true);
    return () => {
      window.removeEventListener("pointerdown", clearFileNotice, true);
      window.removeEventListener("keydown", clearFileNotice, true);
    };
  }, [mine, clearFileNotice]);
  // The tab was left (the pane unmounts) or another palette was chosen: gone with it.
  useEffect(() => clearFileNotice, [clearFileNotice]);
  return (
    <>
      <p role={mine?.refusal ? "alert" : "status"} className="sr-only">
        {mine?.spoken ?? ""}
      </p>
      {mine !== null ? (
        <ActionNotice
          refusal={mine.refusal}
          announce={false}
          maxWidth={244}
          className="absolute top-full right-0 z-10 mt-1"
        >
          <span aria-hidden>{mine.text}</span>
        </ActionNotice>
      ) : null}
    </>
  );
}
