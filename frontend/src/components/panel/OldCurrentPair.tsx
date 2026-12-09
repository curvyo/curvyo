import { useId } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { cssColor } from "@/lib/styleColor";

interface Half {
  /** `#RRGGBBAA`, `null` while mixed. */
  hex: string | null;
  mixed: boolean;
}

interface OldCurrentPairProps {
  /** "Stroke" or "Fill": names the restore button. */
  name: string;
  old: Half;
  current: Half;
  /** Old differs from the current colour of at least one object: the left half acts. */
  differs: boolean;
  /** The thread the old colour carries ("Madeira Polyneon 1147"), `""` for none (UX notes U30). */
  oldThread?: string;
  onRestore: () => void;
  onReturnFocus: () => void;
}

function parts(hex: string): { rgb: number; opacity: number } {
  return {
    rgb: Number.parseInt(hex.slice(1, 7), 16),
    opacity: (Number.parseInt(hex.slice(7, 9), 16) / 255) * 100,
  };
}

/** One 28 x 28 half: the colour at its alpha over the checkerboard, a hatch for a mix. */
function HalfFace({ half, patternId }: { half: Half; patternId: string }) {
  return (
    <>
      <svg aria-hidden className="absolute inset-0 size-full">
        <defs>
          <pattern id={`${patternId}-checker`} width="14" height="14" patternUnits="userSpaceOnUse">
            <rect width="14" height="14" fill="var(--checker-a)" />
            <rect width="7" height="7" fill="var(--checker-b)" />
            <rect x="7" y="7" width="7" height="7" fill="var(--checker-b)" />
          </pattern>
          <pattern
            id={`${patternId}-hatch`}
            width="8"
            height="8"
            patternUnits="userSpaceOnUse"
            patternTransform="rotate(45)"
          >
            <rect width="8" height="8" fill="var(--checker-a)" />
            <rect width="4" height="8" fill="var(--mixed-hatch)" />
          </pattern>
        </defs>
        <rect width="100%" height="100%" fill={`url(#${patternId}-${half.mixed || half.hex === null ? "hatch" : "checker"})`} />
      </svg>
      {half.hex !== null && !half.mixed ? (
        <span
          className="absolute inset-0"
          style={{ background: cssColor(parts(half.hex).rgb, parts(half.hex).opacity) }}
        />
      ) : null}
    </>
  );
}

/**
 * The old and current swatch pair (`specs/0022-color-management` criteria 4 to 6, UX notes U2): one
 * 56 x 28 element, the left half "old" as a button that restores it, the right half "current" as a
 * display. When nothing differs the button is inert (`aria-disabled`, still a Tab stop, not dimmed).
 */
export function OldCurrentPair({ name, old, current, differs, oldThread = "", onRestore, onReturnFocus }: OldCurrentPairProps) {
  const id = useId();
  const lower = name.toLowerCase();
  const tip = differs
    ? old.mixed || old.hex === null
      ? "Restore original colors"
      : `Restore ${old.hex}${oldThread === "" ? "" : `, ${oldThread}`}`
    : old.mixed || old.hex === null
      ? "Old colors: mixed"
      : `Old ${lower} color ${old.hex}`;
  return (
    <span
      className="relative flex h-7 w-14 shrink-0 overflow-hidden rounded-[5px] border border-[var(--swatch-border)]"
      data-colour-pair=""
    >
      <Tooltip side="left" content={tip}>
        <button
          type="button"
          aria-label={differs ? `Restore old ${lower} color` : `Old ${lower} color`}
          aria-disabled={differs ? undefined : true}
          onClick={(event) => {
            if (!differs) {
              event.preventDefault();
              return;
            }
            onRestore();
            // A pointer press returns the focus to the canvas, Enter or Space keeps it.
            if (event.detail > 0) {
              onReturnFocus();
            }
          }}
          className={`relative block h-7 w-7 shrink-0 overflow-hidden outline-none focus-visible:z-10 focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)] ${
            differs ? "cursor-pointer" : "cursor-default"
          }`}
        >
          <HalfFace half={old} patternId={`${id}-old`} />
        </button>
      </Tooltip>
      <span aria-hidden className="pointer-events-none absolute inset-y-0 left-7 w-px bg-white" />
      <span aria-hidden className="relative block h-7 w-7 shrink-0 overflow-hidden">
        <HalfFace half={current} patternId={`${id}-cur`} />
      </span>
      <span aria-hidden className="pointer-events-none absolute inset-0" style={{ boxShadow: "inset 0 0 0 1px #fff" }} />
    </span>
  );
}
