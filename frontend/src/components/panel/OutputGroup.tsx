import { ChevronsUp, Crosshair, Download, Plus, Shirt } from "lucide-react";
import { GLYPH, SECTION_HEADING } from "@/components/ui/looks";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { OutputActions } from "@/components/panel/OutputActions";
import { OutputChecks } from "@/components/panel/OutputChecks";
import { OutputPick } from "@/components/panel/OutputPick";
import { PagePointsBlock } from "@/components/panel/PagePointsBlock";
import { SettingsValueField } from "@/components/panel/SettingsNumberFields";
import { ToolOrderList } from "@/components/panel/ToolOrderList";
import { ToggleButton } from "@/components/ui/toggle-button";
import { Tooltip } from "@/components/ui/tooltip";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import type { OutputApi } from "@/hooks/useOutput";
import { sendLinkOf } from "@/lib/connectorLink";
import type { OperationId } from "@/lib/operationsView";
import { setOriginCause } from "@/lib/machineControls";
import { AnchorGrid } from "@/components/panel/AnchorGrid";
import { StartPointPick } from "@/components/panel/StartPointPick";
import { EXPORT_NAME, START_DAMAGED, machineLineParts } from "@/lib/outputText";
import { type Check, type StartValue, startCheckPick } from "@/lib/outputView";
import { parseMeasure } from "@/lib/printAndCutView";
import { isTauri } from "@/platform/host";
import { keepUnits } from "@/lib/keepUnits";
import { connectorsStore, inCloudGroup } from "@/lib/cloudConnectors";
import { linkUsable } from "@/lib/cloudFooter";

/**
 * The output group at the end of the Operations tab of a laser page
 * (`specs/0029-laser-job-preview-and-output` `ux-notes.md` 6.3 to 6.6), after the Fixture jobs
 * section: the machine line, the Start pick, the checks, the total and Export job file. Nothing in
 * it is a number to type; a wrong number is fixed where it lives and every name in a check is a
 * way there. Export is the one recorded exception to "Hidden, not disabled" (M5): `aria-disabled`,
 * still a Tab stop, the reason as tooltip and description.
 */
export function OutputGroup({
  api,
  onReturnFocus,
  onOpenOperation,
  onUnfoldOperation,
  onFixturePick,
}: {
  api: OutputApi;
  onReturnFocus: () => void;
  /** A check's operation: its row selected, unfolded and scrolled into view in the list above. */
  /** `focus` names the row's field the check points at (`dither`, `lowest_power`), else `null`. */
  onOpenOperation: (id: OperationId, focus: "dither" | "lowest_power" | null) => void;
  /** Unfolds an operation's row in the list above, the focus kept (a line that selects items). */
  onUnfoldOperation: (id: OperationId) => void;
  /** The "Fixture jobs" check: expand the section and focus its pick. */
  onFixturePick: () => void;
}) {
  const view = api.view;
  const startButton = useRef<HTMLButtonElement>(null);
  const [startRequest, setStartRequest] = useState(0);
  const [pointRequest, setPointRequest] = useState(0);
  const send = api.view?.send ?? null;
  // A machine bound to an enrolled connector sends through its transport in either build
  // (`specs/yccg-cloud` ux-notes 22.5): the session learns the bindings, the link its usability.
  const connectors = useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const bound = inCloudGroup()
    ? JSON.stringify(Object.fromEntries(connectors.flatMap((row) => row.profiles.map((id) => [id, row.room]))))
    : "{}";
  const cloudBound = send !== null && send.address.startsWith("cloud:");
  const usable = linkUsable(isTauri, cloudBound ? send.address : "");
  const entry = useLinkEntry(send?.profileId ?? null, send?.address ?? "", usable && send !== null, true);
  const spelling = usable ? sendLinkOf(entry) : "browser";
  const sendProfile = send?.profileId ?? null;
  const { applyLink, applyMachine, willStart, applyCloudBound } = api.send;
  useEffect(() => {
    applyCloudBound(bound);
  }, [bound, applyCloudBound]);
  useEffect(() => {
    if (sendProfile !== null) applyLink(sendProfile, spelling);
  }, [sendProfile, spelling, applyLink]);
  useEffect(() => {
    if (sendProfile !== null) applyMachine(entry);
  }, [sendProfile, entry, applyMachine]);
  // The controller's work offset places a profile point used as Start (`specs/0140` `adrs.md` P3).
  const reported = entry.status?.work_offset ?? null;
  const [offsetX, offsetY] = reported ?? [null, null];
  const { setWorkOffset } = api;
  useEffect(() => {
    if (offsetX !== null && offsetY !== null) setWorkOffset(offsetX, offsetY);
  }, [offsetX, offsetY, setWorkOffset]);
  if (view === null) return null;
  const machine = machineLineParts(view.machine);
  const press = (check: Check) => {
    const target = check.target;
    if (target.kind === "items") {
      api.selectItems(target.ids);
      if (target.unfold !== null) onUnfoldOperation(target.unfold);
    }
    else if (target.kind === "operations" && target.ids.length > 0) onOpenOperation(target.ids[0], target.focus);
    else if (target.kind === "fixture_pick") onFixturePick();
    // "Start point is missing. Pick one above." opens the point pick (LP20), any other the Start pick.
    else if (target.kind === "start_pick" && startCheckPick(start) === "point") setPointRequest((count) => count + 1);
    else if (target.kind === "start_pick") setStartRequest((count) => count + 1);
    else if (target.kind === "move") api.showMove(target.index);
  };
  const start = view.start;
  const options = (start?.options ?? []).map((option) => ({
    id: option.value,
    name: option.label,
    pickable: true,
    note: null,
  }));
  const current = start?.options.find((option) => option.value === start.value);
  const exportOn = view.export.enabled;
  const describedBy = "output-export-reason";
  const fixtureLine = view.total?.fixtures ?? null;
  const marksRow = view.referenceMarks === null ? null : (
    // `specs/x0k2-continue-job` `ux-notes.md` 18.2: right after the Start pick on a laser page, after the machine line (and Tool order) on a CNC page; it stays on and
    // enabled when the job makes no marks, and a muted state line says why.
    <>
      <ToggleButton
        icon={Plus}
        label="Reference marks"
        pressed={view.referenceMarks.on}
        onPressedChange={(on) => api.setReferenceMarks(on)}
        onReturnFocus={onReturnFocus}
        // The reason line is the switch's description while it shows (ux-notes 18.2).
        extra={view.referenceMarks.on && view.referenceMarks.reason !== null ? { "aria-describedby": "reference-marks-reason" } : undefined}
      />
      {view.referenceMarks.on && view.referenceMarks.reason !== null ? (
        <p id="reference-marks-reason" className="text-xs text-[var(--panel-muted-fg)]" data-reference-marks-reason>
          {view.referenceMarks.reason}
        </p>
      ) : null}
    </>
  );
  return (
    <section aria-label="Output" data-output-group className="flex flex-col gap-2">
      <Divider />
      <h3 className={SECTION_HEADING}>Output</h3>
      {view.fabric === null ? null : (
        // `specs/0160` `ux-notes.md` 22.5: an information line, not a check.
        <p className="flex items-center gap-1 text-xs text-[var(--toolbar-icon)]" title={view.fabric} data-output-fabric>
          <Shirt size={12} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="shrink-0 text-[var(--panel-muted-fg)]" />
          <span className="truncate">{view.fabric}</span>
        </p>
      )}
      <p className="text-xs text-[var(--toolbar-icon)]" data-output-machine>
        <span className="font-semibold">{machine.name}</span>
        <span className="text-[var(--panel-muted-fg)]">{machine.rest}</span>
      </p>
      {view.notes.map((note) => (
        // `specs/0161` `ux-notes.md` 28.2: a plain line under the machine line, not a check.
        <p key={note} className="text-xs text-[var(--panel-muted-fg)]" data-output-note>
          {note}
        </p>
      ))}
      {view.trimOver === null ? null : (
        // `specs/0160` `ux-notes.md` 23.6: under the machine line and the fabric line, above the
        // checks.
        <SettingsValueField
          label="Trim over"
          name="Trim over, mm"
          value={view.trimOver}
          track={{ min: 1, max: 50, step: 0.5, decimals: 1 }}
          unit="mm"
          unitWords="millimetres"
          width={228}
          onCommit={(text) => api.setTrimOver(text)}
          onReturnFocus={onReturnFocus}
        />
      )}
      {view.tools === null ? null : (
        // `specs/0161` `ux-notes.md` 21.2: under the machine line, above the checks, only while
        // the job uses two or more tools.
        <ToolOrderList
          tools={view.tools}
          onGroup={(on) => api.setGroupByTool(on)}
          onMove={(id, to) => api.moveTool(id, to)}
          onReturnFocus={onReturnFocus}
        />
      )}
      {start !== null ? null : marksRow}
      {view.raiseOver === null ? null : (
        // `specs/3q0n` `ux-notes.md` 17.3: only while the page has a fixture; it only lifts rapids.
        <ToggleButton
          icon={ChevronsUp}
          label="Raise over fixtures"
          pressed={view.raiseOver}
          onPressedChange={(on) => api.setRaiseOver(on)}
          onReturnFocus={onReturnFocus}
        />
      )}
      {start === null ? null : (
        // No Start pick on a family page (UX unify 6).
        <OutputPick
          label="Start"
          Icon={Crosshair}
          value={start.value ?? ""}
          valueText={start.damaged ? START_DAMAGED : (current?.label ?? "Machine origin")}
          options={options}
          buttonRef={startButton}
          openRequest={startRequest}
          onPick={(id) => api.setStart(id as StartValue)}
          onReturnFocus={onReturnFocus}
          dataName="data-start-pick"
        />
      )}
      {start === null || start.point === null ? null : (
        <StartPointPick view={start.point} api={api} openRequest={pointRequest} onReturnFocus={onReturnFocus} />
      )}
      {start === null || start.userOrigin === null ? null : (
        <UserOriginRow point={start.userOrigin} api={api} onReturnFocus={onReturnFocus} />
      )}
      {/* LP21: under the Start block's last row (the point pick or the User origin X and Y). */}
      {start === null || start.anchor === null ? null : (
        <AnchorGrid pressed={start.anchor.pressed} onPress={(key) => api.setAnchor(key)} onReturnFocus={onReturnFocus} />
      )}
      {start === null ? null : marksRow}
      {view.pagePoints === null ? null : (
        // `specs/0140-laser-positioning` LP12: after the Start block and Reference marks, before the checks.
        <PagePointsBlock
          view={view.pagePoints}
          api={api}
          head={{
            present: usable && send !== null && entry.link === "paired",
            cause: setOriginCause(entry),
            at: entry.status?.position ? [entry.status.position[0], entry.status.position[1]] : null,
          }}
        />
      )}
      {view.checks.length > 0 ? (
        <>
          <Divider />
          <OutputChecks
            checks={view.checks}
            onPress={press}
            onAction={(check) =>
              check.action !== null &&
              (check.action.label === "Add Lettering"
                ? api.addLettering()
                : api.scalePower(check.action.operations, check.action.label === "Scale all"))
            }
            onReturnFocus={onReturnFocus}
          />
        </>
      ) : null}
      {view.total ? <Divider /> : null}
      {view.total ? (
        <section aria-label="Total" role="status" aria-atomic="true" className="flex flex-col gap-0.5">
          {view.total.time === null ? null : (
            <p className="text-sm leading-4 font-semibold text-[var(--toolbar-icon)]">{keepUnits(view.total.time)}</p>
          )}
          {view.total.runs === null ? null : (
            <p className="text-xs tabular-nums text-[var(--panel-muted-fg)]" data-total-runs>
              {view.total.runs.before}
              <button
                type="button"
                onClick={() => api.selectRunning()}
                className="rounded-[5px] underline outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              >
                {view.total.runs.button}
              </button>
              {view.total.runs.after}
            </p>
          )}
          {fixtureLine === null ? null : (
            <p className="text-xs tabular-nums text-[var(--panel-muted-fg)]" data-total-fixtures>
              <button
                type="button"
                onClick={() => api.selectItems(fixtureLine.ids)}
                className="rounded-[5px] underline outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              >
                {fixtureLine.button}
              </button>
              {fixtureLine.after}
            </p>
          )}
          <p className="text-xs tabular-nums text-[var(--panel-muted-fg)]">{keepUnits(view.total.lengths)}</p>
        </section>
      ) : null}
      <OutputActions
        api={api}
        view={view}
        starting={entry.startStep}
        willStart={willStart}
        exportButton={
          <Tooltip side="top" content={exportOn ? null : view.export.tooltip}>
            <button
              type="button"
              data-export-job
              aria-label={EXPORT_NAME}
              aria-disabled={exportOn ? undefined : true}
              aria-describedby={exportOn ? undefined : describedBy}
              onClick={(event) => {
                if (!exportOn) return;
                void api.exportJob();
                if (event.detail > 0) onReturnFocus();
              }}
              className={`flex h-8 min-w-0 flex-1 items-center justify-center gap-2 rounded-[5px] text-sm outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 ${
                exportOn
                  ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)] hover:brightness-110"
                  : "cursor-default bg-[var(--field-disabled-bg)] text-[var(--field-disabled-fg)]"
              }`}
            >
              <Download {...GLYPH} aria-hidden />
              <span aria-hidden>{EXPORT_NAME}</span>
            </button>
          </Tooltip>
        }
        exportReason={
          exportOn ? null : (
            <span id={describedBy} className="sr-only">
              {view.export.tooltip}
            </span>
          )
        }
        onReturnFocus={onReturnFocus}
      />
    </section>
  );
}

const ORIGIN_MESSAGES = { range: "Enter a number from -10000 to 10000" } as const;

/** Up and Down step 0.01 mm, Shift 0.1 mm (`specs/0118` W43, the `0121` Mark row rules). */
function stepOrigin(text: string, key: string, shift: boolean): string | null {
  const value = parseMeasure(text);
  if (typeof value !== "number" || (key !== "ArrowUp" && key !== "ArrowDown")) return null;
  const step = (shift ? 0.1 : 0.01) * (key === "ArrowUp" ? 1 : -1);
  return (Math.round((value + step) * 100) / 100).toFixed(2);
}

/** The User origin row under the Start pick while User origin is picked (`specs/0118` W43): the
 * stored point in bed mm, each commit one step. */
function UserOriginRow({
  point,
  api,
  onReturnFocus,
}: {
  point: { x: number; y: number };
  api: OutputApi;
  onReturnFocus: () => void;
}) {
  const submit = (axis: "x" | "y", text: string): string => {
    const value = parseMeasure(text);
    if (value === undefined || value === null) return "invalid:range";
    const next = axis === "x" ? { ...point, x: value } : { ...point, y: value };
    return api.typeUserOrigin(next.x, next.y) ? "committed" : "unchanged";
  };
  return (
    <div role="group" aria-label="User origin" data-user-origin className="-mt-1 flex gap-2">
      {(["x", "y"] as const).map((axis) => (
        <div key={axis} className="relative">
          <span
            aria-hidden
            className="pointer-events-none absolute top-1/2 left-2 z-10 -translate-y-1/2 text-xs text-[var(--panel-muted-fg)]"
          >
            {axis.toUpperCase()}
          </span>
          <EntryField
            label={`User origin ${axis.toUpperCase()}`}
            shown={point[axis].toFixed(2)}
            mixed={false}
            suffix="mm"
            width={118}
            inputMode="decimal"
            align="right"
            onSubmit={(text) => submit(axis, text)}
            stepText={(text, key, shift) => stepOrigin(text, key, shift)}
            messages={ORIGIN_MESSAGES}
            onReturnFocus={onReturnFocus}
          />
        </div>
      ))}
    </div>
  );
}

/** The 1 px rule between the group's parts (draft 02 `.hr`): before the group, the checks and the
 * total. */
function Divider() {
  return (
    <div
      aria-hidden
      data-output-divider
      className="my-0.5 h-px w-full shrink-0"
      style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }}
    />
  );
}
