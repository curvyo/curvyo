import { OctagonX, TriangleAlert } from "lucide-react";
import { useRef } from "react";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { ALERT_GLYPH_CLASS, AlertLine } from "@/components/ui/notice";

import { checkPrefix } from "@/lib/outputText";
import type { Check } from "@/lib/outputView";

const TEXT_BUTTON =
  "rounded-[5px] underline outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

/**
 * Where the keyboard focus goes after an acting button's line left (`specs/qg91-machine-heads`
 * `ux-notes.md` 12.4): the next line's acting button (now at the same place), else the first
 * button of the first remaining check, else Send to machine.
 */
function focusAfterAction(list: HTMLElement | null, index: number): void {
  requestAnimationFrame(() => {
    const actions = list?.querySelectorAll<HTMLElement>("[data-check-action]") ?? [];
    const next = actions[index] ?? list?.querySelector<HTMLElement>("button");
    (next ?? document.querySelector<HTMLElement>("[data-send-job]") ?? document.querySelector<HTMLElement>("[data-export-job]"))?.focus();
  });
}

/**
 * The checks of the Output tab (`specs/0029-laser-job-preview-and-output` UX notes 6.3): blocks,
 * then warns, each a `listitem` on the alert line look (block `--field-invalid`, warn ink), an sr-only
 * prefix and the text. The name or count that leads the text is an underlined text button: its
 * way to where the cause is fixed. A line may end in a second text button that acts (Scale power,
 * Scale all; `specs/qg91-machine-heads` HU16): one undo step, no notice. Every button is a Tab stop
 * in list order.
 */
export function OutputChecks({
  checks,
  onPress,
  onAction,
  onReturnFocus,
}: {
  checks: Check[];
  onPress: (check: Check) => void;
  /** The acting button of `check`; whether it changed anything. */
  onAction?: (check: Check) => boolean;
  /** A pointer press of an acting button returns the focus to the canvas. */
  onReturnFocus?: () => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  return (
    <ul ref={list} role="list" aria-label="Checks" className="flex flex-col gap-2">
      {checks.map((check, index) => (
        <li key={index} className="py-0.5">
          {/* The alert line look (`docs/ui-elements.md` §16): a block in its colour with
           * OctagonX, a warning in ink with TriangleAlert; a standing list, so no live role. */}
          <AlertLine
            announce={false}
            icon={
              check.severity === "block" ? (
                <OctagonX {...SMALL_GLYPH} aria-hidden className={ALERT_GLYPH_CLASS} />
              ) : (
                <TriangleAlert {...SMALL_GLYPH} aria-hidden className={ALERT_GLYPH_CLASS} />
              )
            }
            tone={check.severity === "block" ? "alert" : "warn"}
          >
            <span className="sr-only">{checkPrefix(check)}</span>
            {check.before}
            {check.button !== "" && check.target.kind !== "none" ? (
              <button type="button" onClick={() => onPress(check)} className={TEXT_BUTTON}>
                {check.button}
              </button>
            ) : (
              check.button
            )}
            {check.after}
            {check.action !== null && onAction !== undefined && (
              <>
                {" "}
                <button
                  type="button"
                  data-check-action=""
                  onClick={(event) => {
                    const keyboard = event.detail === 0;
                    const actionIndex = checks.slice(0, index).filter((c) => c.action !== null).length;
                    if (!onAction(check)) return;
                    if (keyboard) focusAfterAction(list.current, actionIndex);
                    else onReturnFocus?.();
                  }}
                  className={TEXT_BUTTON}
                >
                  {check.action.label}
                </button>
              </>
            )}
          </AlertLine>
        </li>
      ))}
    </ul>
  );
}
