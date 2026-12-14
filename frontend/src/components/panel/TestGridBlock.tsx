import { Hash, TriangleAlert } from "lucide-react";
import { useId } from "react";

import { BarField } from "@/components/TestGridBar";
import { MaterialPick } from "@/components/panel/MaterialPick";
import { OperationGlyph, TestGridGlyph } from "@/components/panel/OperationGlyphs";
import { PresetStrip } from "@/components/panel/PresetStrip";
import { ToggleButton } from "@/components/ui/toggle-button";
import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import { Tooltip } from "@/components/ui/tooltip";
import { SECTION_HEADING } from "@/components/ui/looks";
import type { TestGridToolApi } from "@/hooks/useTestGridTool";
import type { SetKind } from "@/lib/operationSettingsView";
import {
  CELL_STEP,
  PARAM_STEP,
  PARAM_WORD,
  axisFieldName,
  axisKeys,
  axisStep,
  axisUnit,
  barName,
  fieldUnit,
  sharedFieldName,
} from "@/lib/testGridBar";
import type { AxisFields, TestGridBarView } from "@/lib/testGridView";

const KINDS: readonly { kind: SetKind; word: string }[] = [
  { kind: "cut", word: "Cut" },
  { kind: "score", word: "Score" },
  { kind: "engrave", word: "Engrave" },
  { kind: "image", word: "Image" },
];

const FIELD = "flex items-center";

/** The Dither strip's words: Floyd-Steinberg is shortened, its full name is the tooltip. */
function ditherWord(label: string): string {
  return label === "Floyd-Steinberg" ? "Floyd" : label;
}

interface BlockProps {
  tool: TestGridToolApi;
  view: TestGridBarView;
  onReturnFocus: () => void;
}

function Field(props: BlockProps & { name: string; prefix: string; unit: string; fieldKey: string; value: number; width: number; step: number }) {
  return <BarField {...props} className={FIELD} messageFromLeft />;
}

/** One axis: its heading, the Parameter switch, Min and Max side by side, Count under Min. */
function AxisRows({ side, axis, tool, view, onReturnFocus }: BlockProps & { side: "columns" | "rows"; axis: AxisFields }) {
  const keys = axisKeys(side);
  const caption = side === "columns" ? "Columns" : "Rows";
  // The Rows "None" choice is the power ramp: one row, no Min, Max or Count (UX 16.1).
  const ramp = side === "rows" && view.ramp;
  const options: ToggleOption<string>[] = [
    ...(side === "rows" ? ["none"] : []),
    ...axis.offered,
  ].map((param) => ({
    value: param,
    label: param === "none" ? "None" : PARAM_WORD[param as AxisFields["param"]],
    tooltip: "",
    icon: null,
    text: param === "none" ? "None" : PARAM_WORD[param as AxisFields["param"]],
  }));
  const columns = options.length > 3 ? 2 : options.length;
  const field = (part: "Min" | "Max" | "Count", key: string, value: number) => (
    <Field
      name={axisFieldName(side, part, axis)}
      prefix={part}
      unit={axisUnit(part, axis)}
      fieldKey={key}
      value={value}
      width={120}
      step={axisStep(part, axis)}
      view={view}
      tool={tool}
      onReturnFocus={onReturnFocus}
    />
  );
  return (
    <div role="group" aria-label={caption} className="flex flex-col gap-1">
      <h3 className={SECTION_HEADING}>{caption}</h3>
      <ToggleGroup<string>
        label={`${caption} parameter`}
        options={options}
        value={ramp ? "none" : axis.param}
        onChange={(param) => tool.setAxis(side, param as AxisFields["param"] | "none")}
        itemWidth={Math.floor(244 / columns)}
        columns={columns}
        onReturnFocus={onReturnFocus}
      />
      {ramp ? null : (
        <>
          <div className="flex gap-1">
            {field("Min", keys.min, axis.min)}
            {field("Max", keys.max, axis.max)}
          </div>
          {field("Count", keys.count, axis.count)}
        </>
      )}
    </div>
  );
}

/**
 * The Test grid block of the Style tab (`specs/0112-test-grid-and-materials` revision 2026-12-07,
 * `ux-notes.md` 17): every setting the Test grid tool's bar holds, for the one selected grid, first
 * in the tab. Kind, the inline Material pick, the shared values on no axis, the Picture and Dither
 * of an Image grid, Cell size, Columns and Rows. The fields commit like the bar's (Enter or
 * leaving, Escape reverts, Up and Down step); each commit is one step "Edit test grid".
 */
export function TestGridBlock({
  tool,
  view,
  onNewMaterial,
  onReturnFocus,
}: BlockProps & {
  /** "New material": the Materials tab opens with its form; `grid` is the node id JSON. */
  onNewMaterial: (grid: string) => void;
}) {
  const fitId = useId();
  const shared = (param: "power" | "speed" | "passes" | "interval") => view.shared.find((one) => one.param === param);
  const sharedField = (param: "power" | "speed" | "passes" | "interval", width: number) => {
    const one = shared(param);
    if (!one) return null;
    return (
      <Field
        key={param}
        name={sharedFieldName(param)}
        prefix={PARAM_WORD[param]}
        unit={fieldUnit(param)}
        fieldKey={param}
        value={one.value}
        width={width}
        step={PARAM_STEP[param]}
        view={view}
        tool={tool}
        onReturnFocus={onReturnFocus}
      />
    );
  };
  const pair = [sharedField("power", 120), sharedField("passes", 120)].filter((one) => one !== null);
  const speed = sharedField("speed", 244);
  const interval = sharedField("interval", 120);
  const hasCrosshatch = view.crosshatch !== null;
  const kindOptions: ToggleOption<SetKind>[] = KINDS.map((one) => ({
    value: one.kind,
    label: one.word,
    tooltip: "",
    icon: <OperationGlyph kind={one.kind} />,
    text: one.word,
  }));
  const dither = view.dither;
  return (
    <div role="group" aria-label={barName(view)} aria-describedby={view.fit ? fitId : undefined} className="flex w-[244px] flex-col gap-4">
      <div className="flex h-6 items-center gap-1.5 text-[var(--toolbar-icon)]">
        <TestGridGlyph size={16} />
        <span className="text-[13px] font-semibold">Test grid</span>
        <span className="flex-1" />
        {view.id !== null ? (
          <Tooltip side="left" content="Test id">
            <span className="font-mono text-[13px] font-semibold tracking-[0.08em]">{view.id}</span>
          </Tooltip>
        ) : null}
      </div>
      <div className="flex flex-col gap-1">
        <ToggleGroup<SetKind>
          label="Kind"
          options={kindOptions}
          value={view.kind}
          onChange={(kind) => tool.setKind(kind)}
          itemWidth={122}
          columns={2}
          onReturnFocus={onReturnFocus}
        />
        <MaterialPick
          subject="Test grid"
          name="Material"
          value={view.material?.name ?? "None"}
          mixed={false}
          currentId={view.material?.id ?? null}
          entries={view.materials.map((one) => ({ id: one.id, name: one.name, thicknessMm: one.thicknessMm ?? 0, kinds: [] }))}
          disabledFor={() => null}
          onPick={(id) => tool.pickMaterial(id)}
          onNew={() => onNewMaterial(view.group === null ? "" : JSON.stringify(view.group))}
        />
      </div>
      {pair.length > 0 || speed || interval || hasCrosshatch ? (
        <div className="flex flex-col gap-1">
          {pair.length > 0 ? <div className="flex gap-1">{pair}</div> : null}
          {speed}
          {interval || hasCrosshatch ? (
            <div className="flex items-center gap-1">
              {interval}
              {hasCrosshatch ? (
                <ToggleButton
                  look="icon"
                  icon={Hash}
                  label="Crosshatch"
                  tooltip="Crosshatch"
                  pressed={view.crosshatch === true}
                  onPressedChange={(on) => tool.setCrosshatch(on)}
                />
              ) : null}
            </div>
          ) : null}
        </div>
      ) : null}
      {view.picture !== null ? (
        <div className="flex flex-col gap-1">
          {view.picture.selectedOffered ? (
            <ToggleGroup<"ramp" | "selected">
              label="Picture"
              options={[
                { value: "ramp", label: "Ramp", tooltip: "", icon: null, text: "Ramp" },
                { value: "selected", label: "Selected picture", tooltip: "", icon: null, text: "Selected picture" },
              ]}
              value={view.picture.value}
              onChange={(source) => tool.setPicture(source)}
              itemWidth={122}
              columns={2}
              onReturnFocus={onReturnFocus}
            />
          ) : null}
          {dither !== null ? (
            <PresetStrip
              label="Dither"
              width="w-full"
              tooltipSide="top"
              fixedRows={{ breakAfter: dither.modes.length > 3 ? [dither.modes[2].value] : [] }}
              cells={dither.modes.map((mode) => ({
                id: mode.value,
                content: ditherWord(mode.label),
                label: mode.label,
                tooltip: ditherWord(mode.label) === mode.label ? "" : mode.label,
              }))}
              value={dither.value}
              onPress={(mode) => tool.setDither(mode)}
              onReturnFocus={() => undefined}
            />
          ) : null}
        </div>
      ) : null}
      <Field
        name="Cell size, millimetres"
        prefix="Cell size"
        unit="mm"
        fieldKey="cell"
        value={view.cellMm}
        width={120}
        step={CELL_STEP}
        view={view}
        tool={tool}
        onReturnFocus={onReturnFocus}
      />
      <AxisRows side="columns" axis={view.columns} view={view} tool={tool} onReturnFocus={onReturnFocus} />
      <AxisRows side="rows" axis={view.rows} view={view} tool={tool} onReturnFocus={onReturnFocus} />
      {view.fit ? (
        <p id={fitId} role="alert" className="flex items-start gap-1 text-xs" style={{ color: "var(--field-invalid)" }}>
          <TriangleAlert size={12} className="mt-[2px] shrink-0" aria-hidden="true" />
          <span>{view.fit}</span>
        </p>
      ) : null}
      <div role="status" aria-live="polite" aria-atomic="true" className="sr-only">
        {tool.status}
      </div>
    </div>
  );
}
