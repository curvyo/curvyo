import { useEffect, useLayoutEffect, useRef, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { placeReadout } from "@/lib/readoutPlacement";

/** How long the pointer must rest near a start ring before the chip shows (`0172` criterion 23). */
const CHIP_DELAY_MS = 600;
/** The chip's constant offset from the pointer, up and to the right (the hint chip's own). */
const CHIP_OFFSET_PX = 12;

interface StartsHereChipProps {
  /** The path direction view is on in the Node or Select tool. */
  active: boolean;
  getSession: () => WasmSession | null;
  containerRef: React.RefObject<HTMLDivElement | null>;
}

/**
 * The "Starts here" chip (`0172` UX notes 5.3; `docs/design-system.md`, "Starts here chip"): the
 * hint-chip surface, shown 600 ms after the pointer rests within 16 px of a start ring with the
 * direction view on, anchored once, gone on a press, a key, a move or when the ring is left. Rust
 * decides what is "near" (`direction_start_near`, never during a drag).
 */
export function StartsHereChip({ active, getSession, containerRef }: StartsHereChipProps) {
  const [anchor, setAnchor] = useState<{ x: number; y: number } | null>(null);
  const chipRef = useRef<HTMLDivElement>(null);
  const [sizes, setSizes] = useState({
    chip: { width: 0, height: 0 },
    canvas: { width: Number.POSITIVE_INFINITY, height: Number.POSITIVE_INFINITY },
  });

  useEffect(() => {
    const container = containerRef.current;
    if (!container || !active) {
      return undefined;
    }
    let timer: number | undefined;
    const hide = () => {
      window.clearTimeout(timer);
      setAnchor(null);
    };
    const onMove = (event: PointerEvent) => {
      hide();
      if (event.buttons !== 0) {
        return;
      }
      const bounds = container.getBoundingClientRect();
      const at = { x: event.clientX - bounds.left, y: event.clientY - bounds.top };
      timer = window.setTimeout(() => {
        const session = getSession();
        if (!session) {
          return;
        }
        const point = session.screen_to_document(at.x, at.y);
        const { x, y } = point;
        point.free();
        if (session.direction_start_near(x, y).length === 2) {
          setAnchor(at);
        }
      }, CHIP_DELAY_MS);
    };
    container.addEventListener("pointermove", onMove);
    container.addEventListener("pointerdown", hide);
    container.addEventListener("pointerleave", hide);
    window.addEventListener("keydown", hide);
    return () => {
      window.clearTimeout(timer);
      container.removeEventListener("pointermove", onMove);
      container.removeEventListener("pointerdown", hide);
      container.removeEventListener("pointerleave", hide);
      window.removeEventListener("keydown", hide);
      setAnchor(null);
    };
  }, [active, getSession, containerRef]);

  useLayoutEffect(() => {
    const chip = chipRef.current;
    const container = containerRef.current;
    if (!chip || !container) {
      return;
    }
    const next = {
      chip: { width: chip.offsetWidth, height: chip.offsetHeight },
      canvas: { width: container.clientWidth, height: container.clientHeight },
    };
    setSizes((previous) =>
      previous.chip.width === next.chip.width &&
      previous.chip.height === next.chip.height &&
      previous.canvas.width === next.canvas.width &&
      previous.canvas.height === next.canvas.height
        ? previous
        : next,
    );
  }, [anchor, containerRef]);

  if (!anchor) {
    return null;
  }
  const placement = placeReadout(anchor, sizes.chip, sizes.canvas, CHIP_OFFSET_PX);
  return (
    <div
      ref={chipRef}
      aria-hidden
      className="pointer-events-none absolute z-10 rounded-[8px] p-2 text-xs whitespace-nowrap"
      style={{
        left: placement.left,
        top: placement.top,
        background: "var(--toolbar-bg)",
        color: "var(--toolbar-icon)",
      }}
    >
      Starts here
    </div>
  );
}
