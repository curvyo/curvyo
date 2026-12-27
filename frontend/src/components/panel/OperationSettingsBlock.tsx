import { Diff, Link2Off, Pencil, RotateCcw, TriangleAlert } from "lucide-react";
import { useId, useRef, useState, type ReactNode } from "react";

import { MaterialPick } from "@/components/panel/MaterialPick";
import { OperationGlyph } from "@/components/panel/OperationGlyphs";
import { PickControl } from "@/components/panel/PickControl";
import { AirFlowField } from "@/components/panel/AirFlowField";
import { OperationOutputField } from "@/components/panel/OperationOutputField";
import { SettingsNumberFields } from "@/components/panel/SettingsNumberFields";
import type { OperationSettingsApi } from "@/hooks/useOperationSettings";
import {
  blockHead,
  blockSummary,
  canEditMaterial,
  disabledReason,
  fieldName,
  materialDescription,
  materialLine,
  pickChoices,
  pickValue,
  resetStatus,
  stateLines,
  type StateGlyph,
} from "@/lib/operationSettingsRows";
import type { OperationRow } from "@/lib/operationsView";
import type { OperationSettings, PickMaterial, SetView } from "@/lib/operationSettingsView";
import { Button } from "@/components/ui/button";
import { buttonClass, GLYPH } from "@/components/ui/looks";

interface OperationSettingsBlockProps {
  /** The selected operations in list order. */
  rows: readonly OperationRow[];
  pick: readonly PickMaterial[];
  api: OperationSettingsApi;
  /** "Edit material": opens the Materials section on that material. */
  onEditMaterial: (id: string) => void;
  onReturnFocus: () => void;
  /** The block sits in the unfolded row, which already shows the name and kind: no head. */
  embedded?: boolean;
  /** The Interval field, beside Passes of the first set (Engrave and Engrave + Outline,
   * `specs/0111` criterion 19). */
  interval?: ReactNode;
  /** A cell row of a test grid has no material pick: its numbers are the cell's own (`specs/0112` G10). */
  noPick?: boolean;
}

const GLYPHS: Record<StateGlyph, typeof Link2Off> = {
  "not-found": Link2Off,
  differs: Diff,
  warning: TriangleAlert,
};

/** The Output row's width: the number block's, 228 in the mill body and 240 under the laser's list
 * (118 + 118 + 4), so the line is as wide as the Speed field above it (ux-notes 11.2). */
const OUTPUT_WIDTH = { embedded: 228, laser: 240 };

const BUTTON = buttonClass("secondary", "panel", "px-2");

/** The two sets of Engrave + Outline have sub-headings; any other kind has one set and none. */
function SetHeading({ set }: { set: SetView }) {
  return (
    <div className="flex h-6 items-center gap-1 text-xs font-semibold text-[var(--toolbar-icon)]">
      <OperationGlyph kind={set.role === "outline" ? "score" : "engrave"} size={14} />
      {set.role === "outline" ? "Outline" : "Hatch"}
    </div>
  );
}

/**
 * The Settings block of the selected operations (`specs/0028-material-test-library`
 * `ux-notes.md` section 8): the head, the Material pick, the state lines, the number fields (also
 * while pointing: a typed number keeps the link and shows the material's beside it) and the
 * buttons Reset to material and Edit material, each only where it applies. With several
 * operations selected only the pick shows.
 */
export function OperationSettingsBlock({ rows, pick, api, onEditMaterial, onReturnFocus, embedded = false, interval, noPick = false }: OperationSettingsBlockProps) {
  const withSettings = rows.filter((row): row is OperationRow & { settings: OperationSettings } => row.settings !== null);
  const [status, setStatus] = useState("");
  const fieldsRef = useRef<HTMLDivElement>(null);
  const summaryId = useId();
  if (withSettings.length === 0) return null;

  const single = withSettings.length === 1 ? withSettings[0] : null;
  const value = pickValue(withSettings);
  const subject = blockHead(withSettings.map((row) => row.name));
  const material = single?.settings.material ?? null;
  const currentId = single ? (material?.id ?? null) : null;
  const ids = withSettings.map((row) => row.id);

  const picker = (
    <MaterialPick
      subject={subject}
      value={value.text}
      mixed={value.mixed}
      currentId={currentId}
      entries={pick}
      disabledFor={(id) => (single && id !== "" ? disabledReason(single.settings, id) : null)}
      onPick={(id) => {
        setStatus("");
        api.pick(ids, id);
      }}
    />
  );
  // The pick pick (`specs/0146` criterion 13): under the material pick while an operation points to a material.
  const choices = noPick ? null : pickChoices(withSettings);
  const pickPick = choices ? (
    <PickControl label="Use" value={choices.value} available={choices.available} onPress={(kind) => api.usePick(ids, kind)} />
  ) : null;
  // The skip notice belongs to a pick over several operations: it shows under the source row of that group.
  const skip = single === null && api.skip !== null ? (
    <p role="status" className="mt-1 text-xs text-[var(--toolbar-icon)]">
      {api.skip}
    </p>
  ) : null;

  if (single === null) {
    return (
      <div role="group" aria-label={`Settings of ${subject}`} className="flex flex-col gap-1">
        <div className="flex h-6 items-center text-sm font-semibold text-[var(--toolbar-icon)]">{subject}</div>
        {picker}
        {pickPick}
        {skip}
      </div>
    );
  }

  const { settings } = single;
  const lines = stateLines(settings);
  const twoSets = settings.sets.length > 1;
  const showEdit = canEditMaterial(settings, pick);
  return (
    <div role="group" aria-label={`Settings of ${single.name}`} aria-describedby={summaryId} className="flex flex-col gap-1">
      <p id={summaryId} className="sr-only">
        {blockSummary(settings)}
      </p>
      {embedded ? null : (
        <div className="flex h-6 items-center gap-2 text-sm font-semibold text-[var(--toolbar-icon)]">
          {single.kind === "unknown" ? null : <OperationGlyph kind={single.kind} />}
          <span className="min-w-0 truncate" title={single.name}>
            {single.name}
          </span>
        </div>
      )}
      {noPick ? null : picker}
      {pickPick}
      {skip}
      {settings.state === "damaged" ? (
        <p className="flex items-start gap-1 text-xs text-[var(--toolbar-icon)]">
          <TriangleAlert {...GLYPH} aria-hidden className="shrink-0" />
          Damaged settings
        </p>
      ) : null}
      {lines.map((line) => {
        const Glyph = GLYPHS[line.glyph];
        return (
          <p key={line.text} className="flex items-start gap-1 text-xs text-[var(--toolbar-icon)]">
            <Glyph size={16} aria-hidden className="shrink-0" />
            {line.text}
          </p>
        );
      })}
      <div ref={fieldsRef} className="flex flex-col gap-1">
        {settings.sets.map((set, at) => (
          <div key={set.role} className="flex flex-col">
            {twoSets ? <SetHeading set={set} /> : null}
            <SettingsNumberFields
              numbers={set.run}
              maxSpeed={settings.maxSpeedMmMin}
              nameOf={(field) => fieldName(field, set.role, twoSets)}
              lineOf={(field) => materialLine(set, field)}
              descriptionOf={(field) => materialDescription(set, field)}
              onCommit={(field, number) => api.edit(single.id, set.role, field, number)}
              onReturnFocus={onReturnFocus}
              beside={
                at === 0 && (interval || settings.airFlow) ? (
                  <>
                    {interval}
                    {settings.airFlow ? (
                      <AirFlowField
                        value={settings.airFlow.value}
                        fallback={settings.airFlow.default}
                        width={embedded ? 112 : 118}
                        onCommit={(text) => api.airFlow(single.id, text)}
                        onReturnFocus={onReturnFocus}
                      />
                    ) : null}
                  </>
                ) : undefined
              }
              fieldWidth={embedded ? 112 : undefined}
              headW={settings.headW}
            />
          </div>
        ))}
      </div>
      {settings.machineOutput ? (
        // The operation's own output, after the last set and before Reset to material (`ux-notes.md` 11.2).
        <OperationOutputField
          row={settings.machineOutput}
          width={embedded ? OUTPUT_WIDTH.embedded : OUTPUT_WIDTH.laser}
          onPick={(output) => api.machineOutput(single.id, output)}
          onLevel={(text) => api.machineOutputLevel(single.id, text)}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
      {settings.reset || showEdit ? (
        <div className="flex h-7 items-center justify-between gap-2">
          {settings.reset && material ? (
            <button
              type="button"
              aria-label={`Reset to material ${material.name}`}
              onClick={() => {
                if (api.reset(single.id)) setStatus(resetStatus(material.name));
                // The button leaves the tree: the focus moves to the first number field once it
                // shows the material's number (a focused field keeps the text it had).
                window.requestAnimationFrame(() => fieldsRef.current?.querySelector<HTMLElement>('[role="spinbutton"]')?.focus());
              }}
              className={BUTTON}
            >
              <RotateCcw {...GLYPH} aria-hidden />
              Reset to material
            </button>
          ) : (
            <span />
          )}
          {showEdit && material ? (
            <Button icon={Pencil}
              aria-label={`Edit material ${material.name}`}
              onClick={() => onEditMaterial(material.id)}
            >
              Edit material
            </Button>
          ) : null}
        </div>
      ) : null}
      <div role="status" aria-atomic="true" className="sr-only">
        {status}
      </div>
    </div>
  );
}
