import { Ban, Copy, Frame, Grid2x2Plus, Import, Link2, Magnet, Move, Plus, Tag } from "lucide-react";
import type { DropBadgeKind } from "@/lib/dragAnswer";

/** The drop badge beside the pointer (UX notes §2 "Drop badge"). */
export interface DropBadge {
  /** `assign`: a canvas drag over an operation row (`specs/0101` UX notes 6.3); its word is given.
   * `fit`: a move over a fixture slot it fits (`specs/0102` UX notes 7.2), glyph Magnet.
   * `import`: a Library page row over the canvas, "New page" (`specs/0137` UX notes 7.1).
   * `place`: a Library generator row over the canvas, "Add <kind>" (`specs/0151` slice 4).
   * `fill`: a Shift drag over a slot fills every empty slot (`specs/0154` UX notes 5.2). */
  kind: DropBadgeKind | "assign" | "fit" | "import" | "fill" | "place";
  word: string;
  refused: boolean;
  x: number;
  y: number;
}

const GLYPHS: Record<DropBadgeKind, typeof Link2 | null> = {
  none: null,
  clone: Link2,
  not_on_sketch_page: Ban,
  no_sketch: Ban,
  move: Move,
  copy: Copy,
  placed_page: Frame,
  only_on_laser_page: Ban,
};

/** The drop badge (UX notes §2): DOM, `aria-hidden`, no pointer events; glyph and word. */
export function DropBadgePill({
  badge,
  position = "fixed",
}: {
  badge: DropBadge;
  position?: "fixed" | "absolute";
}) {
  const Glyph =
    badge.kind === "assign"
      ? Tag
      : badge.kind === "fit"
        ? Magnet
        : badge.kind === "import"
          ? Import
          : badge.kind === "fill"
            ? Grid2x2Plus
            : badge.kind === "place"
              ? Plus
              : (GLYPHS[badge.kind] ?? Ban);
  return (
    <div
      aria-hidden
      data-drop-badge=""
      className={`pointer-events-none ${position} z-50 flex h-5 items-center gap-1 whitespace-nowrap rounded-[8px] border px-1.5 text-xs`}
      style={{
        left: badge.x,
        top: badge.y,
        background: "var(--toolbar-bg)",
        color: "var(--toolbar-icon)",
        borderColor: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)",
      }}
    >
      <Glyph size={12} />
      {badge.word}
    </div>
  );
}
