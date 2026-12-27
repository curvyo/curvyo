import { ChevronDown, ChevronUp } from "lucide-react";
import { useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { ValueField } from "@/components/panel/ValueField";
import { SMALL_GLYPH, fieldClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { type OperationOutputRow, levelName, outputOfPick, pickName, pickRows } from "@/lib/operationOutputView";
import { CHIP_IS_MESSAGE, outcomeOf } from "@/lib/settingsFieldText";
import { HELP_SETTINGS_FIELD } from "@/lib/sliderNames";

const PICK = fieldClass({ extra: "flex h-7 min-w-0 items-center justify-between gap-1 px-2 text-sm pointer-coarse:min-h-9" });
/** The value slot beside the pick: fixed, so nothing moves when the pick changes. */
const SLOT = 88;
const GAP = 4;

/** A pick row as the list shows it: the detail cut at its end, read as "name, Pin 3, why" and the whole
 * refusal in the tooltip (ux-notes 11.7). */
function pickRowOf(r: ReturnType<typeof pickRows>[number]) {
  const refused = r.detail.includes(" · ");
  return {
    ...r,
    cutDetail: true,
    ariaLabel: [r.name, r.detail.replaceAll(" · ", ", ")].filter((t) => t !== "").join(", "),
    statusFull: refused ? r.detail : undefined,
  };
}

/** The level of an analog output: whole percent 0 to 100 with its bar, as Air flow behaves. */
function LevelField({ row, onCommit, onReturnFocus }: { row: OperationOutputRow & { value: { kind: "level"; pct: number } }; onCommit: (text: string) => string; onReturnFocus: () => void }) {
  const [draft, setDraft] = useState<number | null>(null);
  const shown = draft ?? row.value.pct;
  const at = (p: number) => Math.round(Math.min(1, Math.max(0, p)) * 100);
  const commit = (next: number) => {
    if (next !== row.value.pct) onCommit(String(next));
  };
  return (
    <ValueField
      label=""
      name={levelName(row)}
      text={String(shown)}
      bar={shown / 100}
      mixed={false}
      derived={false}
      resettable={false}
      noResetSlot
      width={SLOT}
      help={HELP_SETTINGS_FIELD}
      unit="%"
      valueNow={shown}
      valueMin={0}
      valueMax={100}
      unitWords="percent"
      defaultText=""
      messages={CHIP_IS_MESSAGE}
      onPreview={(p) => setDraft(at(p))}
      onSettle={() => {
        if (draft !== null) commit(draft);
        setDraft(null);
      }}
      onStep={(steps) => commit(Math.min(100, Math.max(0, shown + steps)))}
      onReset={() => undefined}
      onSubmit={(typed) => outcomeOf(onCommit(typed.trim()))}
      onCancel={() => setDraft(null)}
      onReturnFocus={onReturnFocus}
    />
  );
}

/**
 * The Output row of a laser or mill operation (`specs/bkdk-canonical-machine-interface` S2b-C1,
 * `ux-notes.md` 11.2): the pick of the machine's outputs and, fixed beside it, 88 px for the
 * value: nothing, the word "On" for a digital output, or the level field of an analog one. A pick
 * is one step "Edit output"; the focus comes back to the pick's button; no notice.
 */
export function OperationOutputField({
  row,
  width,
  onPick,
  onLevel,
  onReturnFocus,
}: {
  row: OperationOutputRow;
  /** The block's width in px: the pick takes it less the value slot. */
  width: number;
  /** A pick: 0 is None. */
  onPick: (output: number) => void;
  /** A typed level; the chip, empty when taken. */
  onLevel: (text: string) => string;
  onReturnFocus: () => void;
}) {
  const pickWidth = width - SLOT - GAP;
  const group = useRef<HTMLDivElement>(null);
  return (
    <div ref={group} role="group" aria-label="Output" className="flex flex-col gap-1" style={{ width }}>
      <InlinePickList
        label={row.label}
        listLabel="Output"
        rows={pickRows(row).map(pickRowOf)}
        className={PICK}
        onPick={(id) => {
          onPick(outputOfPick(id));
          // the focus returns to the pick's own button (ux-notes 11.2, 11.7), not to the canvas or the list row
          // a None pick on a machine with no output unmounts the row: focus goes where the owner sends it
          requestAnimationFrame(() => {
            const button = group.current?.querySelector<HTMLElement>('[data-pick-list="operation-output"]');
            if (button) button.focus();
            else onReturnFocus();
          });
        }}
        renderTrigger={(trigger) => (
          <>
            <Tooltip side="bottom" content={row.label}>
              <button
                ref={trigger.buttonRef}
                type="button"
                aria-label={pickName(row)}
                aria-expanded={trigger.open}
                aria-controls={trigger.controls}
                data-pick-list="operation-output"
                className={`${PICK} ${row.missing ? "text-[var(--field-invalid)]" : "text-[var(--toolbar-icon)]"}`}
                style={{ width: pickWidth }}
                onClick={trigger.press}
                onKeyDown={trigger.onKeyDown}
              >
                <span className="min-w-0 truncate">{row.label}</span>
                {trigger.open ? <ChevronUp {...SMALL_GLYPH} aria-hidden /> : <ChevronDown {...SMALL_GLYPH} aria-hidden />}
              </button>
            </Tooltip>
            <div className="flex items-center justify-end" style={{ width: SLOT }}>
              {row.value.kind === "on" ? <span className="px-2 text-xs text-[var(--panel-muted-fg)]">On</span> : null}
              {row.value.kind === "level" ? <LevelField row={{ ...row, value: row.value }} onCommit={onLevel} onReturnFocus={onReturnFocus} /> : null}
            </div>
          </>
        )}
      />
    </div>
  );
}
