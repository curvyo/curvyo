// What a browser's workspace row says about this device's copy (`specs/yccg-cloud` criteria 52 c
// and d, 53 a; ux-notes 20.2 to 20.4): "Receiving..." while its list arrives, greyed "Not available
// offline" while its list is not here and its room cannot be reached, and the tooltip and name of a
// kept workspace or of one whose documents are all here (`here`, which `curvyo-ui-core` words in the
// row's tooltip and name, ux-notes 20.12). Pure and free of imports so the node tests run it; the
// words come in.

/** This device's copy of one workspace. */
export interface CopyFacts {
  /** Its list (marker) is in this browser's storage. */
  listHere: boolean;
  /** How many of its documents are here, and how many it has (from the summary; `null` unknown). */
  documentsHere: number;
  documents: number | null;
  kept: boolean;
  /** The row's list is being fetched and the delay passed. */
  receiving: boolean;
  /** The group's room can be reached. */
  reachable: boolean;
}

/** The words this needs. */
export interface CopyWords {
  receiving: string;
  notAvailableOffline: string;
  /** "Box job is not on this device. Connect to open it." */
  notHereReason: string;
}

/** What this device holds of the workspace, as `cloud_list_row` takes it. */
export type RowHere = "" | "on-device" | "kept";

/** How the row changes; empty strings change nothing. */
export interface CopyMarks {
  /** Replaces line 2. */
  line: string;
  /** The reason of a greyed row (tooltip and `aria-description`). */
  greyed: string;
  busy: boolean;
  here: RowHere;
}

export function copyMarks(facts: CopyFacts, words: CopyWords): CopyMarks {
  const marks: CopyMarks = { line: "", greyed: "", busy: false, here: "" };
  if (facts.receiving) {
    return { ...marks, line: words.receiving, busy: true };
  }
  if (!facts.listHere && !facts.reachable) {
    return { ...marks, line: words.notAvailableOffline, greyed: words.notHereReason };
  }
  if (facts.kept) {
    return { ...marks, here: "kept" };
  }
  const all = facts.listHere && facts.documents !== null && facts.documents > 0 && facts.documentsHere >= facts.documents;
  return all ? { ...marks, here: "on-device" } : marks;
}
