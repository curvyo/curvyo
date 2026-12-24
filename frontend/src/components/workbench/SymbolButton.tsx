import { LoaderCircle } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useId } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_BUTTON } from "@/components/workbench/machineStyles";

const OFF = "aria-disabled:opacity-40 aria-disabled:hover:bg-transparent";
/** The pressed look of a toggle, as the Link corners toggle has it. */
/** The Armed action's accent exception (as Send to machine). */
const ARMED = "border border-[var(--armed-accent)] bg-[var(--armed-accent)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--armed-accent)]";
const ACTIVE = "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:bg-[var(--toolbar-icon-active-bg)]";

interface SymbolButtonProps {
  name: string;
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
  /** The Armed action's accent look (`docs/design-system.md` "Armed action"): the first press of a
   * start through the cloud armed it (`specs/yccg-cloud` ux-notes 22.6); `attributes` name its arm
   * target, so a press on it does not disarm. */
  armed?: { on: boolean; attributes: Record<string, string> };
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
  enabled,
  busy = false,
  cause = null,
  describedBy,
  side = "left",
  tabIndex,
  buttonRef,
  toggle,
  pane,
  armed,
  onFocus,
  onKeyDown,
  onPress,
  children,
}: SymbolButtonProps) {
  const causeId = useId();
  const tip =
    cause === null ? (
      name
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
          aria-label={name}
          aria-disabled={!enabled}
          aria-busy={busy || undefined}
          aria-expanded={toggle?.expanded}
          aria-pressed={pane?.pressed}
          aria-controls={pane ? pane.controls : toggle?.expanded ? toggle.controls : undefined}
          aria-describedby={cause === null ? describedBy : causeId}
          tabIndex={tabIndex}
          data-armed={armed?.on ? true : undefined}
          {...armed?.attributes}
          className={`${ICON_BUTTON} ${OFF} ${armed?.on ? ARMED : toggle?.expanded || pane?.pressed ? ACTIVE : ""}`}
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
