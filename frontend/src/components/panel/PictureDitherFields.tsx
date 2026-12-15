import { AdjustValueField } from "@/components/panel/AdjustValueField";
import { IMAGE_FIELD_LOOK } from "@/lib/imageSettingsRows";
import { ditherFieldTrack } from "@/lib/adjustTrack";
import type { DitherSettings, ImageFieldName } from "@/lib/operationSettingsView";

/**
 * The picture's own dither fields in the Adjustments group (`specs/0135` UX notes §3.10;
 * `specs/cb8k-image-sharpen` criterion 29): Threshold, or Cell size or Line pitch and Angle, as
 * Value fields; nothing for the other modes. The Image operation's Dither block keeps its fields.
 */
export function PictureDitherFields({
  dither,
  onEdit,
  onReturnFocus,
}: {
  dither: DitherSettings;
  /** The refusal text, empty when taken. */
  onEdit: (name: ImageFieldName, value: number) => string;
  onReturnFocus: () => void;
}) {
  const fields = dither.modeField ? [dither.modeField] : dither.screenFields;
  if (fields.length === 0) return null;
  return (
    <div data-dither-fields="" className="flex flex-wrap gap-1">
      {fields.map((field) => (
        <div key={field.field} data-image-field={field.field}>
          <AdjustValueField
            label={field.label}
            name={IMAGE_FIELD_LOOK[field.field].name}
            value={field.value}
            track={ditherFieldTrack(field.field)}
            unit={field.unit}
            width={IMAGE_FIELD_LOOK[field.field].width}
            range={field.range}
            onCommit={(value) => onEdit(field.field, value)}
            onReturnFocus={onReturnFocus}
          />
        </div>
      ))}
    </div>
  );
}
