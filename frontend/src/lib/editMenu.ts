/**
 * The Edit group at the top of the canvas context menu (`specs/0178-canvas-context-menu`): which
 * items show, their key texts and when they are enabled. The acts themselves are the keys' of
 * `0175`; this only decides what the menu offers.
 */

/** The four acts of the group. */
export type EditAct = "copy" | "paste" | "paste-as-new" | "duplicate";

/** What the held copy is, as the window's clipboard reports it. */
export type HeldCopy = "none" | "objects" | "nodes";

export interface EditMenuInput {
  mac: boolean;
  /** The menu opens in these two tools only. */
  tool: "select" | "node";
  objectsSelected: boolean;
  nodesSelected: boolean;
  held: HeldCopy;
  /** A `0172` operation bar is open: the writing items are dimmed (criterion 8). */
  barOpen: boolean;
}

export interface EditMenuItem {
  act: EditAct;
  label: string;
  /** Right-aligned text, "Ctrl+C" or "Cmd+C". */
  keyText: string;
  /** For `aria-keyshortcuts`, "Control+C" or "Meta+C". */
  ariaKeyShortcuts: string;
  enabled: boolean;
}

const ROWS: { act: EditAct; label: string; letter: string; shift: boolean }[] = [
  { act: "copy", label: "Copy", letter: "C", shift: false },
  { act: "paste", label: "Paste", letter: "V", shift: false },
  { act: "paste-as-new", label: "Paste as new object", letter: "V", shift: true },
  { act: "duplicate", label: "Duplicate", letter: "D", shift: false },
];

/** The items in menu order; Paste as new object only while copied nodes are held (criterion 5). */
export function editMenuItems(input: EditMenuInput): EditMenuItem[] {
  const anything = input.objectsSelected || (input.tool === "node" && input.nodesSelected);
  const enabledOf: Record<EditAct, boolean> = {
    copy: anything,
    paste: input.held !== "none" && !input.barOpen,
    "paste-as-new": input.held === "nodes" && !input.barOpen,
    duplicate: input.objectsSelected && !input.barOpen,
  };
  return ROWS.filter((row) => row.act !== "paste-as-new" || input.held === "nodes").map((row) => {
    const shift = row.shift ? "+Shift" : "";
    return {
      act: row.act,
      label: row.label,
      keyText: `${input.mac ? "Cmd" : "Ctrl"}${row.shift ? "+Shift" : ""}+${row.letter}`,
      ariaKeyShortcuts: `${input.mac ? "Meta" : "Control"}${shift}+${row.letter}`,
      enabled: enabledOf[row.act],
    };
  });
}
