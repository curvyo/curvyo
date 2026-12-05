import type { GroupCommand } from "@/lib/groupText";

/**
 * The glyphs of Group and Ungroup (`docs/design-system.md`, row "Command glyphs"): 16 x 16 viewBox
 * drawn at 20px, 1.5px stroke kept absolute, solid shapes, `currentColor`. Group is a rounded
 * frame around two small solid squares; Ungroup is the two squares moved apart, the frame reduced
 * to corner ticks. The squares carry no stroke, so the gaps stay at least 2.4 px at 1x (checked on the glyph sheet by the UX review).
 */

const STROKE = {
  stroke: "currentColor",
  strokeWidth: 1.5,
  strokeLinejoin: "round" as const,
  strokeLinecap: "round" as const,
  vectorEffect: "non-scaling-stroke" as const,
};

/** The frame at (1.5, 1.5), 13 x 13, corners rounded by 2. */
const FRAME = "M3.5 1.5H12.5A2 2 0 0 1 14.5 3.5V12.5A2 2 0 0 1 12.5 14.5H3.5A2 2 0 0 1 1.5 12.5V3.5A2 2 0 0 1 3.5 1.5Z";

/** The four corner ticks of the open frame. */
const TICKS =
  "M1.5 5V3.5A2 2 0 0 1 3.5 1.5H5 M11 1.5H12.5A2 2 0 0 1 14.5 3.5V5 M14.5 11V12.5A2 2 0 0 1 12.5 14.5H11 M5 14.5H3.5A2 2 0 0 1 1.5 12.5V11";

function shapes(command: GroupCommand) {
  if (command === "group") {
    return (
      <>
        <path d={FRAME} fill="none" {...STROKE} />
        <path d="M4.5 4.5H7.25V7.25H4.5ZM8.75 8.75H11.5V11.5H8.75Z" fill="currentColor" />
      </>
    );
  }
  return (
    <>
      <path d={TICKS} fill="none" {...STROKE} />
      <path d="M4 4H6.75V6.75H4ZM9.25 9.25H12V12H9.25Z" fill="currentColor" />
    </>
  );
}

/** The glyph of `command`, 20px, in the colour of the text around it. */
export function GroupGlyph({ command }: { command: GroupCommand }) {
  return (
    <svg width={20} height={20} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      {shapes(command)}
    </svg>
  );
}

/** The square of the clip glyphs (content): x 1.5 to 10.5, y 4.5 to 13.5, corners 1.5. */
const CLIP_SQUARE = "M3 4.5H9A1.5 1.5 0 0 1 10.5 6V12A1.5 1.5 0 0 1 9 13.5H3A1.5 1.5 0 0 1 1.5 12V6A1.5 1.5 0 0 1 3 4.5Z";

/**
 * The glyphs of Set clip and Release clip (`specs/0067-clipping` UX notes 2.2, P3), 16 x 16 at
 * 16px. Set clip: the rounded square (content) with the part inside the circle (clip, centre
 * 10 / 6, radius 4.75) solid and the rest outlined, the circle dashed 2 / 2 (the marking style).
 * Release clip: the square whole and solid, the dashed circle moved up and right, clear of it.
 */
export function ClipGlyph({ command }: { command: "set" | "release" }) {
  const dashed = { ...STROKE, strokeDasharray: "2 2", strokeLinecap: "butt" as const };
  if (command === "release") {
    return (
      <svg width={16} height={16} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
        <path d="M2.5 6.5H6.5A1 1 0 0 1 7.5 7.5V12.5A1 1 0 0 1 6.5 13.5H2.5A1 1 0 0 1 1.5 12.5V7.5A1 1 0 0 1 2.5 6.5Z" fill="currentColor" />
        <circle cx={11.5} cy={4.5} r={3.25} fill="none" {...dashed} />
      </svg>
    );
  }
  return (
    <svg width={16} height={16} viewBox="0 0 16 16" aria-hidden="true" focusable="false">
      <defs>
        <clipPath id="clip-glyph-circle">
          <circle cx={10} cy={6} r={4.75} />
        </clipPath>
      </defs>
      <path d={CLIP_SQUARE} fill="none" {...STROKE} />
      <path d={CLIP_SQUARE} fill="currentColor" clipPath="url(#clip-glyph-circle)" />
      <circle cx={10} cy={6} r={4.75} fill="none" {...dashed} />
    </svg>
  );
}
