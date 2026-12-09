import type { LucideIcon } from "lucide-react";
import type { Ref } from "react";

import { IconButton } from "@/components/ui/icon-button";
import { Tooltip } from "@/components/ui/tooltip";
import { ARM_TRASH, ARM_ZONE } from "@/hooks/useDeleteArm";

const ARMED = "!bg-[var(--destructive)] !text-white";
const PRESSED = "!bg-[var(--toolbar-icon-active-bg)] !text-[var(--toolbar-icon-active-fg)]";

/** A button of the control row: present in every palette, greyed in place with its cause. */
export function ControlButton({
  name,
  cause,
  icon,
  onPress,
  armed = false,
  armTarget,
  buttonRef,
  keepFocus = false,
  control,
  pressed,
  eyedropper = false,
  onReturnFocus,
}: {
  name: string;
  cause: string;
  icon: LucideIcon;
  /** `fromKey`: pressed with Enter or Space, not by a pointer. */
  onPress: (fromKey: boolean) => void;
  armed?: boolean;
  armTarget?: string;
  buttonRef?: Ref<HTMLButtonElement>;
  /** The caller moves the focus itself (a file dialog follows). */
  keepFocus?: boolean;
  /** A name for the button in the DOM (`data-control`), for moving the focus to it. */
  control?: string;
  /** A toggle that is on (`aria-pressed`): the pressed look of the toolbar. */
  pressed?: boolean;
  /** The button starts picking from the drawing: a press on it does not end a pick in flight. */
  eyedropper?: boolean;
  onReturnFocus: () => void;
}) {
  const inert = cause !== "";
  return (
    <Tooltip side="left" content={inert ? `${name}\n${cause}` : name}>
      <IconButton
        ref={buttonRef}
        icon={icon}
        look="plain"
        size={28}
        aria-label={name}
        data-control={control}
        data-eyedropper={eyedropper ? "" : undefined}
        aria-pressed={pressed}
        aria-disabled={inert || undefined}
        aria-description={inert ? cause : undefined}
        {...(armTarget ? { [ARM_TRASH]: armTarget, [ARM_ZONE]: armTarget } : {})}
        className={armed ? ARMED : pressed ? PRESSED : ""}
        onClick={(event) => {
          onPress(event.detail === 0);
          // An armed press keeps the focus: leaving the button would disarm it (UX notes U7).
          if (event.detail > 0 && armTarget === undefined && !keepFocus) {
            onReturnFocus();
          }
        }}
      />
    </Tooltip>
  );
}

