import { EntryField } from "@/components/panel/EntryField";
import { Divider } from "@/components/SelectToolbar";
import { CHIP_IS_MESSAGE } from "@/lib/settingsFieldText";

/** The Test cut bar's view as the session sends it (`specs/0159` UX 21.3, 21.4). */
export interface TestCutView {
  /** The operation's id as the session wrote it. */
  id: unknown;
  name: string;
  testId: string;
  cells: number;
  pressureFrom: number;
  pressureTo: number;
  speed: number;
  passes: number;
  maxSpeed: number;
  pressures: number[];
  best: number | null;
  second: number | null;
  bestLine: string | null;
  materials: { id: string; name: string }[];
  notice: string | null;
}

/** What the bar calls: a field edit, the session's message, empty when taken. */
export interface TestCutApi {
  edit: (field: string, text: string) => string;
}

const PILL = "pointer-events-auto flex min-w-0 max-w-full flex-col gap-1 rounded-[8px] px-2 py-1 text-sm";
const CAPTION = "text-xs text-[var(--panel-muted-fg)]";

/**
 * The Test cut bar (`specs/0159-cutting-plotter` `ux-notes.md` 21.3, 21.4) in place of the Select
 * bar for a selected test cut: the test id, Pressure From, To and Cells, and the shared Speed and
 * Passes. The result table, the picks and Save as material are the test detail of the Materials
 * tab (`CutTestDetail`). The session holds every rule and range.
 */
export function TestCutBar({ view, api, onReturnFocus }: { view: TestCutView; api: TestCutApi; onReturnFocus: () => void }) {
  const field = (key: string, label: string, shown: number, suffix: string, width: number) => (
    <label className="flex items-center gap-1">
      <span className={CAPTION}>{label}</span>
      <EntryField
        label={label}
        shown={String(shown)}
        mixed={false}
        messages={CHIP_IS_MESSAGE}
        suffix={suffix}
        width={width}
        onSubmit={(text) => api.edit(key, text)}
        onReturnFocus={onReturnFocus}
      />
    </label>
  );
  return (
    <div className="pointer-events-none flex min-w-0 flex-col gap-1">
      <div
        data-context-bar=""
        role="toolbar"
        aria-label={`Test cut ${view.testId}`}
        className={PILL}
        style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      >
        <div className="flex flex-wrap items-center gap-2">
          <span className={CAPTION}>Test</span>
          <span className="w-[64px] font-mono text-sm text-[var(--toolbar-icon)]">{view.testId}</span>
          <Divider />
          <span className={CAPTION}>Pressure</span>
          {field("pressure_from", "From", view.pressureFrom, "%", 104)}
          {field("pressure_to", "To", view.pressureTo, "%", 104)}
          {field("cells", "Cells", view.cells, "", 88)}
          <Divider />
          {field("speed", "Speed", view.speed, "mm/s", 128)}
          {field("passes", "Passes", view.passes, "×", 88)}
        </div>
        {view.notice ? <p className="text-xs text-[var(--toolbar-icon)]">{view.notice}</p> : null}
      </div>
    </div>
  );
}
