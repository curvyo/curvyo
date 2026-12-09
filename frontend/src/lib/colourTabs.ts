/** The tabs of a colour block and the one each block shows (`specs/0022-color-management`
 * criteria 1 to 3). */
export type ColourTab = "picker" | "palette" | "history";

/** The tab each block shows until the app is closed (criterion 3): not saved, both start on Picker. */
const remembered: Record<"stroke" | "fill", ColourTab> = { stroke: "picker", fill: "picker" };

/** The tab last picked for a block. */
export function rememberedTab(side: "stroke" | "fill"): ColourTab {
  return remembered[side];
}

/** Keeps `tab` as the one `side` shows. */
export function rememberTab(side: "stroke" | "fill", tab: ColourTab): void {
  remembered[side] = tab;
}

/** The id of a tab's panel, for `aria-controls`. */
export const panelId = (idBase: string, tab: ColourTab): string => `${idBase}-panel-${tab}`;

/** The id of a tab, for the panel's `aria-labelledby`. */
export const tabId = (idBase: string, tab: ColourTab): string => `${idBase}-tab-${tab}`;
