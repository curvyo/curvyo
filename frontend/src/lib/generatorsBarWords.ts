// The words and keys of the Generators bar (`specs/0151-generator-ui-polish` slice 4 item 1,
// criteria 2 and 6): the hint line that says in words what the armed segment does, the tooltip of
// a segment, and the bar's roving-focus and Escape rules, as pure functions the bar draws and a
// test runs without a browser.

import type { GeneratorKindEntry } from "@/lib/generatedView";

/** One line of what a built-in segment makes (**Proposal**: wording is the lead's). */
const MAKES: Record<string, string> = {
  "curvyo.generators/box": "a laser box with finger joints",
  "curvyo.generators/gear": "a gear with teeth",
  "curvyo.generators/rounded-box": "a box with rounded corners, bent from one strip",
  "curvyo.generators/path-box": "a box built on a closed outline you pick",
};

/** What the Code family's segment makes. */
const FAMILY_MAKES: Record<string, string> = {
  code: "a QR code, barcode or Data Matrix",
};

/** The noun of a kind's label inside a sentence ("Rounded box" is "rounded box", "QR code" and
 * "EAN-13" stay as written; the rule of `curvyo-ui-core`'s `instance_notice::noun`). */
export function nounOf(label: string): string {
  const upper = (c: string | undefined) => c !== undefined && c !== c.toLowerCase();
  const chars = [...label];
  if ((upper(chars[0]) && upper(chars[1])) || /\d/.test(label) || chars.slice(1).some(upper)) {
    return label;
  }
  return label.toLowerCase();
}

function withArticle(noun: string): string {
  return /^[aeio]/i.test(noun) ? `an ${noun}` : `a ${noun}`;
}

/** The hint line of the bar: what the next click does for the armed segment, empty while none is
 * armed (criterion 2). A kind built from an outline is picked, not placed at the pointer. */
export function hintLine(kinds: readonly GeneratorKindEntry[], armed: string): string {
  const entry = kinds.find((kind) => kind.id === armed);
  if (!entry) {
    return "";
  }
  const noun = nounOf(entry.label);
  return entry.source
    ? `Click an outline to build ${withArticle(noun)} from it.`
    : `Click the canvas to place ${withArticle(noun)}.`;
}

/** The tooltip of a segment (criterion 6): its name, what it makes in one line, and "Loading
 * font…" while the kind waits for the included sans. No built-in segment has a shortcut. */
export function segmentTooltip(kind: GeneratorKindEntry): string {
  const makes = (kind.family ? FAMILY_MAKES[kind.family] : undefined) ?? MAKES[kind.id];
  const text = makes ? `${kind.segment}: ${makes}` : kind.segment;
  return kind.loading ? `${text} (Loading font…)` : text;
}

/** The index of the segment holding the bar's one Tab stop: the pressed one, else the first. */
export function tabStopOf(kinds: readonly GeneratorKindEntry[], armed: string): number {
  const at = kinds.findIndex((kind) => kind.id === armed);
  return at >= 0 ? at : 0;
}

/** Where a key moves the focus among `count` segments from `at`, or `null` when the key is not
 * the bar's (Left, Right, Home, End and the vertical arrows, wrapping; they never arm). */
export function focusTarget(key: string, at: number, count: number): number | null {
  const step = ({ ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 } as Record<string, number>)[key];
  if (step !== undefined) {
    return (at + step + count) % count;
  }
  return key === "Home" ? 0 : key === "End" ? count - 1 : null;
}

/** What Escape does with the focus in the bar: release the armed segment (the tool stays), or,
 * with none armed, give the keyboard back to the canvas where the second Escape leaves the tool. */
export function escapeAction(armed: string): "release" | "canvas" {
  return armed === "" ? "canvas" : "release";
}
