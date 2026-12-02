import { TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import type { WasmSession } from "@/lib/editorSession";
import { decodeMaterialMarkersText, type MaterialMarker } from "@/lib/outputView";

/**
 * The markers of a CNC height map's warnings (`specs/0161-cnc-output` criterion 110, UX 24.3):
 * a 16 px white disc (`--selection-casing`) with `TriangleAlert` 12 px in ink at the move's place, a 12 px hit radius,
 * the check text as tooltip; a press moves the play slider to that move as the check's line
 * does. Not Tab stops (the check's line is the keyboard route). Read once per frame while the
 * Toolpath view is pressed.
 */
export function MaterialMarkers({ getSession }: { getSession: () => WasmSession | null }) {
  const [markers, setMarkers] = useState<MaterialMarker[]>([]);
  useEffect(() => {
    let frame = 0;
    let previous = "";
    const tick = () => {
      const text = getSession()?.cnc_material_markers_json() ?? "[]";
      if (text !== previous) {
        previous = text;
        setMarkers(decodeMaterialMarkersText(text));
      }
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  }, [getSession]);
  return (
    <>
      {markers.map((marker) => (
        <Tooltip key={`${marker.move}-${marker.x}-${marker.y}`} side="top" content={marker.text}>
          <button
            type="button"
            tabIndex={-1}
            aria-label={marker.text}
            data-material-marker={marker.move}
            onClick={() => getSession()?.cnc_show_move(marker.move)}
            className="pointer-events-auto absolute flex size-6 items-center justify-center rounded-full outline-none"
            style={{ left: marker.x - 12, top: marker.y - 12 }}
          >
            <span className="flex size-4 items-center justify-center rounded-full bg-white text-[var(--toolbar-icon)]">
              <TriangleAlert aria-hidden size={12} strokeWidth={1.5} absoluteStrokeWidth />
            </span>
          </button>
        </Tooltip>
      ))}
    </>
  );
}
