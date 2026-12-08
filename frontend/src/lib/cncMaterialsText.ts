/**
 * The words of the About CNC materials page (`specs/hhhm-cnc-materials` criterion 21, UX notes
 * 10.3): the one info page of the Materials group, the page's Safe range, the tool's Flute form and
 * the operation rows, opened by the customer's deliberate (i) buttons. No React and no wasm, so
 * node tests can compare the text with `docs/cnc-materials.md`.
 */
import { infoEntryParts } from "./traceText.ts";

export { infoEntryParts };

/** The name of the info tab in the Properties panel's strip. */
export const CNC_INFO_TAB = "cnc-info";

/** The tab's name and tooltip, and the page's title. */
export const CNC_INFO_TITLE = "About CNC materials";

/** The id of the info page, which an (i) button's `aria-controls` names. */
export const CNC_INFO_PAGE_ID = "cnc-info-page";

/** The page's intro. */
export const CNC_INFO_INTRO =
  "A CNC material holds two ranges from a table book: the cutting speed and the feed per tooth. Curvyo calculates the spindle speed and the feed for the cutter of each operation and for your machine, and says why when your spindle or your machine's feed limit cannot give what the material wants.";

/** The entries in the order of the page, each "Term: text". */
export const CNC_INFO_ENTRIES: readonly string[] = [
  "Cutting speed: How fast the cutting edge moves through the material, v_c, in metres per minute (m/min). A material gives it as a range, for example 250 to 500 m/min for MDF / HDF. The safe range picks one speed inside it; at 25 % that is 312.5 m/min for MDF / HDF.",
  "Feed per tooth: How much material each tooth takes per turn, f_z, in mm (also called chip load). A material gives it as a range over all cutter sizes: a small cutter belongs at the low end, a large one at the high end. Too much breaks a small cutter; too little rubs and burns on a large one. So Curvyo cuts the material's range to a window between 1.5 % and 3 % of the cutter diameter d: the top of the window is the smaller of the material's maximum and 3 % of d, the bottom is the larger of the material's minimum and 1.5 % of d. Where the bottom would lie above the top, the window is the single value at the top. Every operation shows the window it used. Windows and the pick at a safe range of 25 %:",
  "Spindle speed: How fast the spindle turns, n, in revolutions per minute (rpm); it is written to the job as the S word. n = v_c × 1000 / (π × d), with d the cutter diameter in mm (a V-bit's diameter at its top). MDF / HDF at 312.5 m/min gives 31,330 rpm on a 3.175 mm cutter and 16,579 rpm on a 6 mm cutter. Your machine's Spindle min and Spindle max limit n. On a 2,000 to 24,000 rpm spindle the 31,330 rpm become 24,000 rpm, so the 3.175 mm cutter really cuts at 239 m/min, below the material's 250 m/min, and the operation says: \"Spindle-limited: cutting speed 239 m/min, below the material's range.\" Acrylic on the same cutter is limited too, but its 239 m/min is still inside its range of 200 to 500, so nothing is said. A large cutter meets the other end: 25 mm in stainless steel at 50 m/min wants 637 rpm, the spindle turns at least 2,000 rpm, and the cutter cuts at 157 m/min, above the range. Every operation shows the cutting speed and feed per tooth it really cuts at.",
  "Feed: How fast the cutter moves through the material, v_f, in mm/min: v_f = n × z × f_z, with z the number of teeth. Curvyo uses the spindle speed after its limit, so each tooth still takes the feed per tooth the safe range picked. At 25 % on a 2,000 to 24,000 rpm spindle: MDF / HDF, 3.175 mm, 2 teeth: 24,000 rpm, 2,943 mm/min. MDF / HDF, 6 mm, 1 tooth: 16,579 rpm, 1,865 mm/min. Acrylic, 3.175 mm, 2 teeth: 24,000 rpm, 2,858 mm/min. Acrylic, 6 mm, 1 tooth: 14,589 rpm, 1,349 mm/min. Your machine's feed limit caps v_f: at 2,000 mm/min the first example runs at 2,000 mm/min, each tooth takes only 0.0417 mm, under the window's 0.050 mm, and the operation warns of rubbing and burning. The plunge into the material is 40 % of the feed. A number you type on an operation or a tool's own row for the material is used as it is; Reset brings back the calculated one.",
  "Safe range: One slider places both picks inside their ranges: at 0 % the lowest cutting speed and the lowest feed per tooth of the window, at 100 % the highest. v_c = minimum + position × (maximum − minimum), and the same for f_z inside the window. The page has one position, next to its Material; an operation can have its own, and Reset to page returns it to the page's. It starts at 25 %: careful, but off the very bottom of the feed range, where a tooth rubs instead of cutting. Both ends can hurt the cut. Too slow a feed at too many rpm: the tooth rubs instead of cutting, the edge heats up and burns. Too fast a feed at too few rpm: each tooth takes too big a bite and the surface tears out. So when the edge burns, move the slider up: each tooth takes a thicker chip and cuts instead of rubbing. When the surface tears out or the cutter chatters, move it down.",
  "Flute form and teeth: The teeth (flutes) are the cutting edges of a cutter, 1 to 8; the feed grows with their number. Few teeth leave room for chips, which helps plastics and soft metals: acrylic cuts best with one, copper with one or two. Spiral upcut lifts the chips out of the cut: it clears deep slots, but can lift the top face of a sheet and tear out its top edge. Spiral downcut presses the chips down: a clean top edge, but in a deep slot the chips can pack and overheat the cutter. Straight pushes neither way: a neutral choice with a rougher finish. Curvyo calculates nothing from the flute form. It warns when a downcut cutter goes deeper than twice its diameter and when an upcut cutter cuts through a sheet.",
  "Centre cutting: A centre-cutting end mill has edges across its tip and can plunge straight down. One without a centre cut cannot: it needs a pre-drilled hole or a start off the part. Profile and Pocket enter with a straight plunge, so for such a cutter the output group warns. Ball end mills, V-bits and drills always cut at the centre.",
  "Depth per pass: How deep each pass goes. Unless you type it, it is half the cutter diameter (3.175 mm: 1.59 mm; 6 mm: 3 mm) for every material; the safe range does not change it. Metals usually need less: type it on the operation or the tool. A V-carve cuts its full Max depth in one pass, because it looks best that way; type a smaller step-down if your machine needs it.",
  "Materials: The nine built-in materials come from the customer's table book, 2026-12-08. They cannot be changed; Duplicate makes your own copy to change. Cutting speed in m/min, feed per tooth in mm:",
];

/** The window tables under the Feed per tooth entry: a caption and rows of cutter, window, pick. */
export const CNC_WINDOW_TABLES: readonly { caption: string; rows: readonly (readonly [string, string, string])[] }[] = [
  {
    caption: "MDF / HDF, 0.05 to 0.6 mm",
    rows: [
      ["1 mm", "0.030 to 0.030", "0.0300"],
      ["3.175 mm", "0.050 to 0.0953", "0.0613"],
      ["6 mm", "0.090 to 0.180", "0.1125"],
      ["8 mm", "0.120 to 0.240", "0.1500"],
      ["12 mm", "0.180 to 0.360", "0.2250"],
    ],
  },
  {
    caption: "Hardwood, 0.02 to 0.09 mm",
    rows: [
      ["1 mm", "0.020 to 0.030", "0.0225"],
      ["3.175 mm", "0.0476 to 0.0900", "0.0582"],
      ["6 mm", "0.090 to 0.090", "0.0900"],
      ["8 mm", "0.090 to 0.090", "0.0900"],
      ["12 mm", "0.090 to 0.090", "0.0900"],
    ],
  },
];

/** The head of a window table. */
export const CNC_WINDOW_HEAD = ["Cutter", "Window in mm", "At 25 %"] as const;

/** The sentence after the window tables. */
export const CNC_WINDOW_AFTER =
  "A 1 mm cutter in MDF / HDF gets 0.030 mm, below the material's 0.05 mm, because 0.05 mm would be 5 % of its diameter; from 6 mm up a cutter in hardwood stays at the material's maximum of 0.09 mm.";

/** The nine built-in materials under the Materials entry. */
export const CNC_MATERIAL_LINES: readonly string[] = [
  "Softwood: 300 to 500; 0.025 to 0.1.",
  "Hardwood: 200 to 450; 0.02 to 0.09.",
  "MDF / HDF: 250 to 500; 0.05 to 0.6.",
  "Plywood / chipboard: 250 to 500; 0.05 to 0.3.",
  "Acrylic: 200 to 500; 0.03 to 0.1. Best with a single-flute cutter and compressed air or minimum-quantity lubrication.",
  "Brass: 120 to 250; 0.02 to 0.06.",
  "Copper: 80 to 180; 0.015 to 0.04. One or two flutes and minimum-quantity lubrication.",
  "Steel (various): 50 to 120; 0.01 to 0.05. Rough values; the fine tuning is yours.",
  "Stainless steel: 40 to 80; 0.01 to 0.03. Keep the feed as constant as possible: cut, do not rub.",
];

/** The sentence after the material lines. */
export const CNC_MATERIALS_TAIL =
  "Metals need your judgement: cooling, the rigidity of your machine and a small depth per pass matter more than any table. Curvyo proposes numbers inside a comfortable range; it does not decide for you.";

/** The id of an entry's term, which an (i) button scrolls to and focuses (`cnc-info-cutting-speed`). */
export function cncInfoEntryId(term: string): string {
  return `cnc-info-${term.toLowerCase().replace(/[^a-z]+/g, "-")}`;
}

/** The (i) buttons' names, by the entry they open (UX 10.1); no other (i) exists. */
export const CNC_INFO_BUTTONS: Readonly<Record<string, string>> = {
  "cutting speed": "About cutting speed",
  "feed per tooth": "About feed per tooth",
  "safe range": "About safe range",
  "flute form": "About flute form",
};

/** The entry (its term) each (i) opens. */
export const CNC_INFO_TARGETS: Readonly<Record<string, string>> = {
  "cutting speed": "Cutting speed",
  "feed per tooth": "Feed per tooth",
  "safe range": "Safe range",
  "flute form": "Flute form and teeth",
};

/** Splits "v_c" and "f_z" into plain and subscript parts so the page can set the letter after the
 * underscore as a subscript; `docs/cnc-materials.md` keeps the plain text. */
export function formulaParts(text: string): { text: string; sub: boolean }[] {
  const parts: { text: string; sub: boolean }[] = [];
  let last = 0;
  for (const match of text.matchAll(/\b([vfn])_([a-z])\b/g)) {
    const at = match.index ?? 0;
    parts.push({ text: text.slice(last, at) + match[1], sub: false }, { text: match[2], sub: true });
    last = at + match[0].length;
  }
  parts.push({ text: text.slice(last), sub: false });
  return parts;
}
