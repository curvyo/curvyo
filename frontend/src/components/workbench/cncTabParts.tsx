/** The parts the Tools and materials tab shares between its two groups: the tool kinds and their
 * glyphs, a committed text field, the armed trash's text and the in-place rename field
 * (`specs/0161-cnc-output` `ux-notes.md` 18.5, 20.1; `specs/hhhm-cnc-materials` `ux-notes.md` 1 to 3). */
import { useState } from "react";

import { iconButtonClass } from "@/components/ui/looks";
import { RenameField as RenameInput } from "@/components/ui/rename-field";

/** The tool kinds of the add bar, in its order, with their words (`0161` 18.5). */
export const KINDS = [
  { kind: "flat", word: "Flat end mill", add: "Add flat end mill" },
  { kind: "ball", word: "Ball end mill", add: "Add ball end mill" },
  { kind: "v_bit", word: "V-bit", add: "Add V-bit" },
  { kind: "drill", word: "Drill", add: "Add drill" },
] as const;

export type ToolKind = (typeof KINDS)[number]["kind"];

/** The body outline of each kind's glyph: square, round, pointed or drill end (`0161` 18.5, 19.4). */
const BODIES: Record<ToolKind, string> = {
  flat: "5.25,6 10.75,6 10.75,15 5.25,15",
  ball: "5.25,6 10.75,6 10.75,12.5 8,15 5.25,12.5",
  v_bit: "5.25,6 10.75,6 8,15",
  drill: "5.25,6 10.75,6 10.75,13 8,15 5.25,13",
};

/** A tool's glyph (`0161` 18.5, N25): the shank and the body of its kind, 16 grid, ink. */
export function CncToolGlyph({ kind, size = 16 }: { kind: ToolKind; size?: number }) {
  const body = BODIES[kind];
  const flutes = kind === "v_bit" ? [] : kind === "flat" ? ["5.25,9 10.75,7", "5.25,13 10.75,11"] : ["5.25,9 10.75,7", "5.25,12 10.75,10"];
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth={1.5} strokeLinejoin="round" aria-hidden className="shrink-0">
      <polygon points="6.25,1 9.75,1 9.75,6 6.25,6" />
      <polygon points={body} />
      {flutes.map((f) => (
        <polyline key={f} points={f} strokeWidth={1} />
      ))}
    </svg>
  );
}

/** The armed text, its name cut so it keeps 70 characters (`ux-notes.md` 20.1). */
export function armText(name: string): string {
  const head = "Press again to delete ";
  const tail = ". Pages keep their copy.";
  const room = 70 - head.length - tail.length;
  return `${head}${name.length > room ? `${name.slice(0, room - 1)}…` : name}${tail}`;
}

export const ICON = iconButtonClass("plain", 24);
/** The same icon button after the first press of a delete: filled red. */
export const ARMED_ICON = iconButtonClass("armed", 24);
export const MUTED = "text-[11px] text-[var(--panel-muted-fg)]";

/** A name typed in place, the shared rename field: Enter or leaving commits, Escape cancels
 * (`ux-notes.md` 20.1). `height` is the row's minus 4 px. */
export function RenameField({
  name,
  label,
  height,
  onDone,
}: {
  name: string;
  label: string;
  height: 20 | 24;
  onDone: (text: string | null) => void;
}) {
  const [text, setText] = useState(name);
  return (
    <RenameInput
      autoFocus
      height={height}
      aria-label={label}
      maxLength={40}
      value={text}
      onChange={(e) => setText(e.target.value)}
      onBlur={() => onDone(text)}
      onKeyDown={(e) => {
        if (e.key === "Enter") onDone(text);
        if (e.key === "Escape") onDone(null);
        e.stopPropagation();
      }}
      className="flex-1"
    />
  );
}

