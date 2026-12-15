import { Download, X } from "lucide-react";
import { useEffect, useRef } from "react";

import { AdjustGlyph } from "@/components/panel/AdjustGlyphs";
import { AiStepBody, ModelLicence } from "@/components/panel/AiStepBody";
import { Button } from "@/components/ui/button";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { AiSteps } from "@/lib/aiSteps";
import type { BackgroundToggle as ToggleView } from "@/lib/adjustmentsView";
import { ARM_GUARD_MS } from "@/lib/deleteArm";

/** The Remove background step glyph at the toggle's 16 px. */
function Glyph() {
  return <AdjustGlyph kind="remove_background" />;
}

/**
 * The Remove background toggle of Laser (auto) (`specs/cb8k` criteria 21 to 23, `ux-notes.md`
 * §3): a toggle button that stands for the picture's Remove background step, its state row
 * under it and the Model licence line. Before the first download the consent box comes first
 * and nothing is written (criterion 22); while pressed the step's own body shows progress,
 * Cancel, the stored result, Out of date and Run. Off cancels a download or a Run.
 */
export function BackgroundToggle({ view, steps }: { view: ToggleView; steps: AiSteps | null }) {
  const cancelRef = useRef<HTMLButtonElement>(null);
  const shownAt = useRef(0);
  const asking = view.consent !== null;
  const stillAsking = useRef<AiSteps | null>(null);
  useEffect(() => {
    stillAsking.current = asking ? steps : null;
    if (!asking) return;
    shownAt.current = performance.now();
    cancelRef.current?.focus();
  }, [asking, steps]);
  // Leaving the consent (another selection, another tab) cancels it, as Escape does; Download
  // ends the asking without a dismiss.
  useEffect(
    () => () => {
      stillAsking.current?.dismiss("background");
    },
    [],
  );
  return (
    <div data-background-toggle="" className="flex w-full flex-col gap-1">
      <ToggleButton
        label="Remove background"
        icon={Glyph}
        pressed={view.pressed}
        onPressedChange={(on) => {
          // A second press while asking leaves it off, with no undo step.
          if (asking) steps?.dismiss("background");
          else void steps?.toggleBackground(on);
        }}
      />
      {asking ? (
        <div
          className="mt-1 flex w-full flex-col gap-2 rounded-[5px] border border-[var(--field-border)] p-2"
          onKeyDown={(event) => {
            if (event.key !== "Escape") return;
            event.stopPropagation();
            event.preventDefault();
            steps?.dismiss("background");
          }}
        >
          <p className="text-xs text-[var(--toolbar-icon)]">{view.consent}</p>
          <div className="flex gap-2">
            <Button icon={X} ref={cancelRef} className="flex-1" onClick={() => steps?.dismiss("background")}>
              Cancel
            </Button>
            <Button
              variant="primary"
              icon={Download}
              className="flex-1"
              onClick={() => {
                if (performance.now() - shownAt.current >= ARM_GUARD_MS) void steps?.consentBackground();
              }}
            >
              Download
            </Button>
          </div>
        </div>
      ) : null}
      {view.pressed && view.row !== null && view.body !== null ? (
        <div className="mt-1">
          <AiStepBody index={view.row} body={view.body} steps={steps} />
        </div>
      ) : (
        <ModelLicence steps={steps} kind="background" />
      )}
    </div>
  );
}
