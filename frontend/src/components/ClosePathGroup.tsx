import { Circle, Triangle } from "lucide-react";

import { buttonClass, GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { useActionNotice } from "@/hooks/useActionNotice";
import {
  CLOSE_BUTTONS,
  closeDimmed,
  closeNoticeMs,
  closeNoticeText,
  closeTooltipNote,
  type ClosePathResult,
  type ClosePathState,
} from "@/lib/penText";

interface ClosePathGroupProps {
  state: ClosePathState;
  /** Runs the command with a join; the host syncs the session. */
  onClose: (join: "sharp" | "smooth") => ClosePathResult;
  /** Called after a mouse press, so the tool letters keep working; a key press leaves the focus
   * on the button. */
  onReturnFocus: () => void;
  tool: string;
  selectionCount: number;
  /** A keyboard press ran the command: the bar moves focus when the group leaves the tree
   * (`0172` criterion 18). */
  onKeyboardPress?: () => void;
}

/**
 * The Close path group at the end of the Node bar (`docs/design-system.md`, row "Close path
 * group"; `specs/0034-pen-path-extension/` criteria 18 to 21): a label and two text buttons,
 * Sharp and Smooth. Commands, not toggles. Dimmed (`aria-disabled`, still focusable, inert, the
 * tooltip says why) when the editing set holds no open path or open outline of a compound path
 * with three or more nodes (`0055` criterion 7). The notice of the last press sits 4 px below the
 * pressed button, right-aligned to the group.
 */
export function ClosePathGroup({
  state,
  onClose,
  onReturnFocus,
  tool,
  selectionCount,
  onKeyboardPress,
}: ClosePathGroupProps) {
  const dimmed = closeDimmed(state);
  const { notice, show } = useActionNotice(tool, selectionCount, () => {});
  return (
    <>
      <div className="mx-1 h-5 w-px bg-border" aria-hidden />
      <div className="relative flex items-center gap-1">
        <div role="group" aria-label="Close path" className="flex items-center gap-1">
          <span className="px-1 text-xs text-[var(--panel-muted-fg)]">Close path</span>
          {CLOSE_BUTTONS.map((button) => (
            <Tooltip
              key={button.join}
              side="bottom"
              content={
                <div className="max-w-[260px]">
                  <div className="font-semibold whitespace-nowrap">{button.title}</div>
                  <div className="whitespace-nowrap">{button.rule}</div>
                  <div style={{ color: "var(--panel-muted-fg)" }}>{closeTooltipNote(state)}</div>
                </div>
              }
            >
              <button
                type="button"
                aria-label={button.name}
                aria-disabled={dimmed}
                onClick={(event) => {
                  if (dimmed) {
                    event.preventDefault();
                    return;
                  }
                  const result = onClose(button.join);
                  const text = closeNoticeText(result);
                  // A clean success has no notice: the closed outline is the feedback (customer
                  // rule of 2026-10-31). Skipped paths are worth a line.
                  const partial = result.skipped > 0 || (result.skippedOutlines ?? 0) > 0;
                  if (text !== null && partial) {
                    show("success", text, closeNoticeMs(text));
                  }
                  // `detail` is 0 for keyboard activation, 1 or more for a mouse click.
                  if (event.detail > 0) {
                    onReturnFocus();
                  } else {
                    onKeyboardPress?.();
                  }
                }}
                className={buttonClass("secondary", "bar")}
              >
                {button.join === "sharp" ? (
                  <Triangle {...GLYPH} aria-hidden />
                ) : (
                  <Circle {...GLYPH} aria-hidden />
                )}
                {button.label}
              </button>
            </Tooltip>
          ))}
        </div>
        {/* The live region is always in the tree, visually hidden, so its text change is
            announced; the visible notice is a text-only copy. */}
        <p role="status" className="sr-only">
          {notice?.text ?? ""}
        </p>
        {notice && (
          <p
            aria-hidden
            className="pointer-events-none absolute top-full right-0 z-30 mt-1 max-w-[360px] rounded-[8px] bg-[var(--toolbar-bg)] px-2 py-1 text-xs text-[var(--toolbar-icon)]"
            style={{ boxShadow: "var(--panel-elevation-shadow)" }}
          >
            {notice.text}
          </p>
        )}
      </div>
    </>
  );
}
