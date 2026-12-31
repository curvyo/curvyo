/**
 * One connector of the Connectors section (`specs/0177` ux-notes 2.2): the 40 px row with its
 * state line, which opens the body.
 */
import { ChevronDown, ChevronRight, CircleAlert, Server } from "lucide-react";
import { type ReactNode, type RefObject } from "react";

import { GLYPH, SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { connector_cloud_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface RowLine {
  text: string;
  failure: boolean;
  /** A connector that answers reads in the toolbar's ink, any other muted. */
  reachable: boolean;
}

export function ConnectorShell({
  name,
  line,
  open,
  onToggle,
  headerRef,
  children,
}: {
  name: string;
  line: RowLine;
  open: boolean;
  onToggle: (next: boolean) => void;
  headerRef?: RefObject<HTMLButtonElement | null>;
  children: ReactNode;
}) {
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <li className="flex flex-col">
      {/* Always there: a tooltip that comes and goes would remount the button and drop its focus. */}
      <Tooltip side="left" content={line.text}>
        <button
          ref={headerRef}
          type="button"
          aria-expanded={open}
          aria-label={connector_cloud_text("row-name", name, line.text, "")}
          onClick={() => onToggle(!open)}
          onKeyDown={(e) => {
            if (e.key === "ArrowRight") onToggle(true);
            if (e.key === "ArrowLeft") onToggle(false);
          }}
          className="flex min-h-10 items-center gap-2 rounded-[6px] px-1 text-left pointer-coarse:min-h-11"
        >
          <Chevron {...SMALL_GLYPH} aria-hidden className="shrink-0" />
          <Server {...GLYPH} aria-hidden className="shrink-0" />
          <span className="flex min-w-0 flex-col">
            <span className="truncate text-sm">{name}</span>
            <span
              className={`flex items-center gap-1 text-xs ${line.failure ? "text-[var(--destructive)]" : line.reachable ? "text-[var(--toolbar-icon)]" : "text-[var(--panel-muted-fg)]"}`}
            >
              {line.failure ? <CircleAlert size={12} aria-hidden className="shrink-0" /> : null}
              <span className="min-w-0 truncate">{line.text}</span>
            </span>
          </span>
        </button>
      </Tooltip>
      {open ? <div className="ml-4 flex flex-col gap-1">{children}</div> : null}
    </li>
  );
}
