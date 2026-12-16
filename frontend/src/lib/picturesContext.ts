// The panel's handle for the Pictures part of an Image row (`specs/cb8k-image-sharpen` slice 4):
// the open picture's Adjustments group and its commands, given around the Operations tab.
import { createContext } from "react";

import type { AdjustmentsApi } from "@/hooks/useAdjustments";

/** What the Pictures part needs from the panel: the open picture's group and its commands. */
export interface PicturesHost {
  adjust: AdjustmentsApi;
  onToggleBeforeAfter: () => void;
  onReturnFocus: () => void;
}

/** Given by the properties panel around the Operations tab, so the rows need no prop chain. */
export const PicturesContext = createContext<PicturesHost | null>(null);

