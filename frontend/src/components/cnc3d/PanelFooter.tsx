import { Pause, Play } from "lucide-react";
import { useLayoutEffect, useRef, useState } from "react";

import { RemovedText } from "@/components/PlayBar";
import { SLIDER_INSET_PX, SLIDER_THUMB_PX, SliderMarks } from "@/components/ui/slider";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { CncPanelApi } from "@/hooks/useCncPanel";
import { useSliderPointer } from "@/hooks/useSliderPointer";
import { useSliderWheel } from "@/hooks/useSliderWheel";
import { TWO_LINE_FOOTER_PX } from "@/lib/cncPanelView";
import { readoutParts } from "@/lib/outputText";

const INSET = SLIDER_INSET_PX;
const TARGET_HEIGHT = 24;

/**
 * The CNC 3D preview pane's own Play (`specs/aavx-cnc-3d-preview-panel` criterion 3, UX §4): Play
 * or Pause, the "3D run position" slider and the readout, the tool-change text and "Removed"; two
 * lines from 520 px of pane width, three below. Its position is the pane's own: it never moves
 * the play bar. Disabled, not hidden, while the job has no move.
 */
export function PanelFooter({ api, width }: { api: CncPanelApi; width: number }) {
  const view = api.view;
  const track = useRef<HTMLDivElement>(null);
  const [trackWidth, setTrackWidth] = useState(200);
  useLayoutEffect(() => {
    const element = track.current;
    if (!element) return undefined;
    const read = () => setTrackWidth(element.getBoundingClientRect().width);
    read();
    const observer = new ResizeObserver(read);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  useSliderWheel(track);
  const enabled = view?.enabled ?? false;
  const fraction = view?.fraction ?? 1;
  const inner = Math.max(1, trackWidth - 2 * INSET);
  const thumbLeft = INSET + fraction * inner;
  const at = (x: number) => Math.min(1, Math.max(0, (x - INSET) / inner));
  const pointer = useSliderPointer({
    thumb: () => ({ at: { x: thumbLeft, y: TARGET_HEIGHT / 2 }, radius: SLIDER_THUMB_PX / 2 }),
    onClick: (point) => api.seek(at(point.x)),
    onDrag: (point) => api.seek(at(point.x)),
    onDragEnd: () => {},
    onDoubleClick: () => {},
  });
  const playing = view?.playing ?? false;
  const Glyph = playing ? Pause : Play;
  const name = playing ? "Pause" : "Play";
  const readout = enabled ? (view?.readout ?? "") : "";
  const wide = width >= TWO_LINE_FOOTER_PX;
  const readoutText = (
    <span data-cnc-3d-readout className="flex shrink-0 items-center gap-1 whitespace-nowrap text-xs tabular-nums text-[var(--toolbar-icon)]">
      {readoutParts(readout).map((part, index) => (
        <span key={index} className={part.muted ? "text-[var(--panel-muted-fg)]" : undefined}>
          {part.text}
        </span>
      ))}
    </span>
  );
  const removed = view?.removed ? <RemovedText text={view.removed} /> : null;
  const toolLine = (
    <p role="status" aria-live="polite" title={view?.toolLine ?? ""} className="h-4 min-w-0 flex-1 truncate text-xs text-[var(--toolbar-icon)]">
      {view?.toolLine ?? ""}
    </p>
  );
  return (
    <footer
      role="group"
      aria-label="3D playback"
      className="flex shrink-0 flex-col gap-1 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2"
    >
      <div className="flex h-9 items-center gap-x-2.5">
        <Tooltip side="top" content={name}>
          <button
            type="button"
            aria-label={name}
            disabled={!enabled}
            onClick={api.togglePlay}
            className="inline-flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] disabled:opacity-40 disabled:hover:bg-transparent"
          >
            <Glyph {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
        <div
          ref={track}
          role="slider"
          tabIndex={enabled ? 0 : -1}
          aria-label="3D run position"
          aria-disabled={!enabled}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(fraction * 100)}
          aria-valuetext={readout}
          className={`group relative min-w-12 flex-1 rounded-[5px] outline-none ${enabled ? "cursor-pointer" : "opacity-40"}`}
          style={{ height: TARGET_HEIGHT, touchAction: "manipulation" }}
          onPointerDown={enabled ? pointer.onPointerDown : undefined}
          onPointerMove={enabled ? pointer.onPointerMove : undefined}
          onPointerUp={enabled ? pointer.onPointerUp : undefined}
          onPointerCancel={enabled ? pointer.onPointerCancel : undefined}
          onKeyDown={(event) => {
            if (enabled && api.key(event.key)) event.preventDefault();
          }}
        >
          <SliderMarks thumbLeft={thumbLeft} />
        </div>
        {wide ? readoutText : null}
      </div>
      {wide ? (
        <div className="flex h-4 items-center gap-2.5">
          {toolLine}
          {removed}
        </div>
      ) : (
        <>
          <div className="flex h-4 items-center justify-between gap-2.5">
            {readoutText}
            {removed}
          </div>
          {toolLine}
        </>
      )}
    </footer>
  );
}
