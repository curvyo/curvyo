import { LoaderCircle } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useId } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_BUTTON } from "@/components/workbench/machineStyles";

const OFF = "aria-disabled:opacity-40 aria-disabled:hover:bg-transparent";
/** The pressed look of a toggle, as the Link corners toggle has it. */
/** The Armed action's accent exception (as Send to machine). */
const ACTIVE = "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]";

interface SymbolButtonProps {
  name: string;
  /** The accessible name where it says more than the tooltip's ("Stop Router"). */
  label?: string;
  enabled: boolean;
  busy?: boolean;
  /** The tooltip's second line and the button's description: why it does not apply. */
  cause?: string | null;
  describedBy?: string;
  side?: "left" | "top";
  tabIndex?: number;
  buttonRef?: (node: HTMLButtonElement | null) => void;
  /** A toggle that opens a region: `aria-expanded`, `aria-controls` and the pressed look. */
  toggle?: { expanded: boolean; controls: string };
  /** A button that opens a pane: `aria-pressed` while the pane shows what it opens, with
   * `aria-controls` always (the Operations toolbar's Jog, `specs/3q0n` UX 6.1). */
  pane?: { pressed: boolean; controls: string };
  /** A mode toggle: `aria-pressed` and the pressed look (Loop, `specs/0140` LP1). */
  pressed?: boolean;
  /** Words after the name on a tooltip without a cause ("Frame · laser 1.0 %") and the
   * button's `aria-description` (`specs/0140` LP10). */
  note?: string;
  onFocus?: () => void;
  onKeyDown?: (event: KeyboardEvent) => void;
  onPress: () => void;
  children: ReactNode;
}

/** A 28 px symbol button of the Connector group and the Machine controls footer; when it does not
 * apply it is greyed and keeps its place, its tab stop and its tooltip, and a press does nothing
 * (`specs/0064` UX notes §3, `specs/0118` UX notes §3). */
export function SymbolButton({
  name,
  label,
  enabled,
  busy = false,
  cause = null,
  describedBy,
  side = "left",
  tabIndex,
  buttonRef,
  toggle,
  pane,
  pressed,
  note,
  onFocus,
  onKeyDown,
  onPress,
  children,
}: SymbolButtonProps) {
  const causeId = useId();
  const tip =
    cause === null ? (
      note === undefined ? name : `${name} · ${note}`
    ) : (
      <>
        <div>{name}</div>
        <div className="text-muted-foreground">{cause}</div>
      </>
    );
  return (
    <>
      <Tooltip side={side} content={tip}>
        <button
          type="button"
          ref={buttonRef}
          aria-label={label ?? name}
          aria-disabled={!enabled}
          aria-busy={busy || undefined}
          aria-expanded={toggle?.expanded}
          aria-pressed={pane?.pressed}
          aria-controls={pane ? pane.controls : toggle?.expanded ? toggle.controls : undefined}
          aria-describedby={cause === null ? describedBy : causeId}
          {...(pressed === undefined ? {} : { "aria-pressed": pressed })}
          {...(note === undefined ? {} : { "aria-description": note.charAt(0).toUpperCase() + note.slice(1) })}
          tabIndex={tabIndex}
          className={`${ICON_BUTTON} ${OFF} ${toggle?.expanded || pane?.pressed || pressed ? ACTIVE : ""}`}
          onFocus={onFocus}
          onKeyDown={onKeyDown}
          onClick={() => {
            if (enabled) onPress();
          }}
        >
          {busy ? <LoaderCircle {...GLYPH} className="animate-spin" /> : children}
        </button>
      </Tooltip>
      {cause === null ? null : (
        <span id={causeId} className="sr-only">
          {cause}
        </span>
      )}
    </>
  );
}
