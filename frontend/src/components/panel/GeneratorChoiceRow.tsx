import { PANEL_LABEL } from "@/components/ui/looks";
import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import type { GeneratorBlockApi } from "@/hooks/useGenerators";
import type { GeneratedRow } from "@/lib/generatedView";

const WIDTH = 244;

/** The rows whose choice strip carries its own visible name: two strips with the same cells
 * (Finder Outer and Inner, `specs/0144` UX notes §3). */
const LABELLED_GROUPS = new Set(["Finder"]);

export function ChoiceRow({
  row,
  api,
  onReturnFocus,
}: {
  row: GeneratedRow;
  api: GeneratorBlockApi;
  onReturnFocus: () => void;
}) {
  if (row.kind.kind !== "choice") {
    return null;
  }
  const count = row.kind.options.length;
  // Four long names wrap into two rows of two (Module shape); four short ones stay in a row
  // (Error correction).
  const wrap = count === 4 && row.kind.options.some((option) => option.label.length > 8);
  const labelled = LABELLED_GROUPS.has(row.group);
  const itemWidth = wrap ? Math.floor(WIDTH / 2) : Math.floor((labelled ? 176 : WIDTH) / count);
  const options: ToggleOption<string>[] = row.kind.options.map((option) => ({
    value: option.id,
    label: option.label,
    tooltip: "",
    icon: <span className="text-sm">{option.label}</span>,
  }));
  const strip = (
    <ToggleGroup
      label={row.label}
      options={options}
      value={typeof row.value === "string" ? row.value : null}
      onChange={(next) => api.setValue(row.key, next)}
      itemWidth={itemWidth}
      columns={wrap ? 2 : undefined}
      onReturnFocus={onReturnFocus}
    />
  );
  return labelled ? (
    <div className="flex w-[244px] items-center gap-2">
      <span className={PANEL_LABEL}>{row.label}</span>
      {strip}
    </div>
  ) : (
    strip
  );
}

