import { AdjustValueField } from "@/components/panel/AdjustValueField";
import { STRENGTH_TRACK } from "@/lib/adjustTrack";
import { STRENGTH_MESSAGE, parseStrength } from "@/lib/adjustText";

interface StrengthProps {
  value: number;
  /** Each value of a drag, a press or a key run: shown, not written. */
  onHold: (value: number) => void;
  /** Escape during a gesture: the stored Strength shows again. */
  onCancel: () => void;
  /** The one write of a gesture or a typed value: the refusal text, empty when taken. */
  onSet: (value: number) => string;
  onReturnFocus: () => void;
}

/**
 * The Strength row of the Adjustments group: one Value field "Strength", 0 to 100 %
 * (`specs/cb8k-image-sharpen` criterion 29, withdrawing `0135` criterion 26's slider). A drag, a
 * press, a key run or a wheel burst is held (its derived line follows) and written once at its
 * end; Escape drops it.
 */
export function AdjustStrength({ value, onHold, onCancel, onSet, onReturnFocus }: StrengthProps) {
  return (
    <div data-adjust-strength="">
      <AdjustValueField
        label="Strength"
        name="Strength"
        value={value}
        track={STRENGTH_TRACK}
        unit="%"
        // 228 px: the picture block inside an unfolded operation row is narrower than the panel's
        // column; the field fits beside the list's scrollbar (customer review of slice 6).
        width={228}
        range={STRENGTH_MESSAGE}
        parse={parseStrength}
        onShow={onHold}
        onDrop={onCancel}
        onCommit={onSet}
        onReturnFocus={onReturnFocus}
      />
    </div>
  );
}
