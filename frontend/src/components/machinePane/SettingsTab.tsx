// The Machine pane's Settings tab (`specs/3q0n-machine-setup-and-jog` slice 1, UX notes section 1):
// the controller's `$` table in groups that are always open, Read, Write, Load and Save, the
// changed rows, and a failure line. Nothing is written but by the press of Write; there is no
// notice after anything that worked.
import { ArrowLeft, CircleAlert, Download, FolderOpen, Info, Lock, RotateCcw, Save, Upload } from "lucide-react";
import { Fragment, useEffect, useRef, useState } from "react";

import { OutputsGroup } from "@/components/machinePane/OutputsGroup";
import { ProgramGroup } from "@/components/machinePane/ProgramGroup";
import { SettingRowView } from "@/components/machinePane/SettingRows";
import { MachineDifferences } from "@/components/workbench/MachineDifferences";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { SECTION_HEADING } from "@/components/ui/looks";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { useMachineSettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { machineNamed } from "@/lib/connectorViews";
import { type SettingsView, decodeSettingsView, diffLines, footerText, groupCount, linkJson } from "@/lib/machineSettingsView";
import { RESUMING, addonsAnswer, pinsAnswer } from "@/lib/addonsView";
import { lostOutputsWrite } from "@/lib/outputsView";
import type { MachineRow } from "@/lib/machinesView";
import { isTauri } from "@/platform/host";

const NO_VIEW: SettingsView = {
  not_read: true,
  member: true,
  groups: [],
  bar: {
    read: { enabled: false, cause: null, busy: false },
    write: null,
    write_count: 0,
    load: false,
    save: { enabled: false, cause: "Nothing to save", busy: false },
  },
  footer: { read_at_ms: null, answered: 0, changed: 0, locked: 0 },
  failure: null,
  lock_line: null,
  program: null,
};

/** The tooltip of a greyed button: its name, then the cause. */
function withCause(name: string, cause: string | null) {
  return cause === null ? undefined : (
    <>
      <div>{name}</div>
      <div className="text-muted-foreground">{cause}</div>
    </>
  );
}

export function SettingsTab({
  row,
  workbenches,
  narrow,
  byKey,
  focusKey,
  focusByKey,
  onReturnFocus,
}: {
  row: MachineRow;
  workbenches: WorkbenchesApi;
  narrow: boolean;
  byKey: boolean;
  /** A row to bring into view ("Show in Settings" of the Set up tab), `null` for none. */
  focusKey: string | null;
  /** The press that asked for it was a key: the row's field takes the focus. */
  focusByKey: boolean;
  onReturnFocus: () => void;
}) {
  const address = row.connection?.connector_address.trim() ?? "";
  const entry = useLinkEntry(row.id, address, isTauri && address !== "", true);
  const machines = workbenches.machines;
  const view = decodeSettingsView(machines.settingsView(row.id, linkJson(entry, isTauri, machineNamed(entry.machines, row.connection?.machine_id ?? null)))) ?? NO_VIEW;
  const io = useMachineSettingsIo(row.id, row.name, address, workbenches);
  const { send } = io;
  const read = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (byKey) read.current?.focus();
  }, [byKey]);
  useEffect(() => {
    if (focusKey === null) return;
    const field = document.querySelector<HTMLElement>(`[data-setting="${focusKey}"]`);
    field?.scrollIntoView({ block: "center" });
    if (focusByKey) field?.querySelector<HTMLElement>("input, button")?.focus();
  }, [focusKey, focusByKey, view.not_read]);
  const pressRead = async () => {
    if (!view.bar.read.enabled || view.bar.read.busy) return;
    await io.read();
  };
  const pressWrite = async () => {
    const write = view.bar.write;
    if (!write || !write.enabled || write.busy) return;
    // A file source shows the diff first; the press of Confirm writes (slice 10a, UX 19.4).
    if (io.review()) return;
    await io.write("settings");
  };
  const pressConfirm = async () => {
    const confirm = view.review?.confirm;
    if (!confirm || !confirm.enabled || confirm.busy) return;
    await io.write("settings");
  };
  const pressLoad = () => io.load();
  const pressSave = async () => {
    if (!view.bar.save.enabled) return;
    await io.save();
  };

  const commands = {
    edit: (key: string, text: string) => {
      const answer = JSON.parse(send<string>((s) => s.machine_settings_edit(row.id, key, text)) ?? "{}") as { error?: string };
      return answer.error ?? "";
    },
    toggle: (key: string, bit: number) => void send((s) => s.machine_settings_toggle(row.id, key, bit)),
    revert: (key: string) => void send((s) => s.machine_settings_revert(row.id, key)),
    onReturnFocus,
  };
  // The Program group stands after Status report and before "Other $ settings" (UX 1.3).
  const other = view.groups.findIndex((g) => g.name === "Other $ settings" || g.name === "Other keys");
  const programAt = other === -1 ? view.groups.length : other;
  const { bar } = view;
  const write = bar.write;
  const failure = view.failure;
  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex h-11 shrink-0 items-center gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)] p-2">
        <Button
          size="bar"
          icon={Download}
          busy={bar.read.busy}
          aria-label="Read settings from the machine"
          aria-disabled={bar.read.enabled ? undefined : true}
          aria-description={bar.read.cause ?? undefined}
          tooltip={withCause("Read settings from the machine", bar.read.cause)}
          onClick={() => void pressRead()}
          ref={read}
        >
          Read
        </Button>
        {write ? (
          <Button
            size="bar"
            icon={Upload}
            variant={bar.write_count > 0 ? "primary" : "secondary"}
            busy={write.busy}
            aria-label={bar.write_count > 0 ? `Write ${bar.write_count} changed settings` : "Write"}
            aria-disabled={write.enabled ? undefined : true}
            aria-description={write.cause ?? undefined}
            tooltip={withCause("Write", write.cause)}
            onClick={() => void pressWrite()}
          >
            {bar.write_count > 0 ? `Write ${bar.write_count}` : "Write"}
          </Button>
        ) : null}
        <span aria-hidden className="mx-2 h-4 w-px bg-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)]" />
        {bar.load ? (
          <Button size="bar" icon={FolderOpen} iconOnly tooltip="Load settings from a file…" onClick={() => void pressLoad()}>
            Load settings from a file…
          </Button>
        ) : null}
        <Button
          size="bar"
          icon={Save}
          iconOnly
          aria-disabled={bar.save.enabled ? undefined : true}
          aria-description={bar.save.cause ?? undefined}
          tooltip={withCause("Save settings to a file…", bar.save.cause) ?? "Save settings to a file…"}
          onClick={() => void pressSave()}
        >
          Save settings to a file…
        </Button>
      </div>
      <div className="shrink-0 px-3">
        <MachineDifferences
          machineId={row.id}
          profileId={row.id}
          address={address}
          place="settings"
          workbenches={workbenches}
          onFocusTarget={() => read.current?.focus()}
        />
      </div>
      {view.member ? (
        <p className="flex shrink-0 items-center gap-1 px-3 pt-2 text-xs text-[var(--panel-muted-fg)]">
          Only an owner changes machine settings.
        </p>
      ) : null}
      {view.lock_line ? (
        <p className="flex shrink-0 items-center gap-1 px-3 pt-2 text-xs text-[var(--panel-muted-fg)]">
          <Lock size={12} aria-hidden />
          {view.lock_line}
        </p>
      ) : null}
      {view.restart_line ? (
        <p className="flex shrink-0 items-center gap-1 px-3 pt-2 text-xs text-[var(--panel-muted-fg)]">
          <RotateCcw size={12} aria-hidden />
          {view.restart_line}
        </p>
      ) : null}
      {view.info ? (
        <p className="flex shrink-0 items-center gap-1 px-3 pt-2 text-xs text-[var(--panel-muted-fg)]">
          <Info size={12} aria-hidden />
          {view.info}
        </p>
      ) : null}
      {failure ? (
        <div className="shrink-0 px-3 pt-2">
          <AlertLine>{failure}</AlertLine>
        </div>
      ) : null}
      {view.review ? (
        <div role="region" aria-label={`Changes to ${view.review.name}`} className="flex min-h-0 flex-1 flex-col gap-2 px-3 py-2">
          {view.review.keys && view.review.keys.length > 0 ? (
            <table
              aria-label={`Changes to ${view.review.name}`}
              tabIndex={0}
              className="min-h-0 flex-1 overflow-auto rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2 text-left font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
            >
              <tbody>
                {view.review.keys.map((k) => (
                  <tr key={k.key} aria-label={`${k.key.replace(/^smoothie:/, "")}, from ${k.from} to ${k.to}`}>
                    <td className="pr-3">{k.key.replace(/^smoothie:/, "")}</td>
                    <td className="pr-1 text-[var(--destructive)]">{`− ${k.from}`}</td>
                    <td className="text-[var(--editor-accent)]">{`+ ${k.to}`}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          ) : (
            <pre
              tabIndex={0}
              className="min-h-0 flex-1 overflow-auto rounded border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
            >
              {diffLines(view.review.diff).map((line, i) => (
                <div
                  key={i}
                  className={
                    line.kind === "add"
                      ? "text-[var(--editor-accent)]"
                      : line.kind === "del"
                        ? "text-[var(--destructive)]"
                        : "text-[var(--panel-muted-fg)]"
                  }
                >
                  {line.text === "" ? " " : line.text}
                </div>
              ))}
            </pre>
          )}
          <p className="text-xs text-[var(--panel-muted-fg)]">{view.review.backup}</p>
          <div className="flex items-center gap-2">
            <Button size="bar" icon={ArrowLeft} variant="secondary" onClick={() => io.closeReview()}>
              Back
            </Button>
            <Button
              size="bar"
              icon={Upload}
              variant="primary"
              busy={view.review.confirm.busy}
              aria-label={`Confirm write of ${view.review.count} ${view.review.count === 1 ? "setting" : "settings"} to ${view.review.name}`}
              aria-disabled={view.review.confirm.enabled ? undefined : true}
              aria-description={view.review.confirm.cause ?? undefined}
              tooltip={withCause("Confirm write", view.review.confirm.cause)}
              onClick={() => void pressConfirm()}
            >
              {`Confirm write of ${view.review.count}`}
            </Button>
          </div>
        </div>
      ) : (
      <div
        role="region"
        aria-label="Machine settings table"
        data-settings-body=""
        tabIndex={0}
        className="min-h-0 flex-1 overflow-y-auto px-3 pb-3 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      >
        {view.not_read ? (
          <p className={`${view.program ? "my-3" : "mt-6"} text-center text-sm text-[var(--panel-muted-fg)]`}>Not read yet.</p>
        ) : (
          view.groups.map((group, index) => (
            <Fragment key={group.name}>
              {view.program && index === programAt ? (
                <>
                  <ProgramGroup program={view.program} machineId={row.id} workbenches={workbenches} index={index} />
                  <Outputs machineId={row.id} workbenches={workbenches} index={index} />
                </>
              ) : null}
              <section
                aria-labelledby={`group-${index}`}
                className={index === 0 ? "" : "mt-2 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pt-2"}
              >
                <h3
                  id={`group-${index}`}
                  className={`${SECTION_HEADING} sticky top-0 z-10 flex h-7 items-center gap-1.5 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)]`}
                >
                  {group.name}
                  <span className="text-[11px] font-normal text-[var(--panel-muted-fg)]">
                    {groupCount(group)}
                  </span>
                </h3>
                <ul>
                  {group.rows.map((r) => (
                    <SettingRowView key={r.key} row={r} narrow={narrow} commands={commands} />
                  ))}
                </ul>
              </section>
            </Fragment>
          ))
        )}
        {view.program && (view.not_read || programAt >= view.groups.length) ? (
          <>
            <ProgramGroup program={view.program} machineId={row.id} workbenches={workbenches} index={view.groups.length} />
            <Outputs machineId={row.id} workbenches={workbenches} index={view.groups.length} />
          </>
        ) : null}
      </div>
      )}
      <footer className="flex h-8 shrink-0 items-center border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] px-3 text-xs text-[var(--panel-muted-fg)]">
        {footerText(view, bar.read.cause)}
      </footer>
    </div>
  );
}

/** The Outputs group after Program (`specs/bkdk` slice 2, UX 7.2): absent while the connector is
 * out of reach or holds no setup for this machine's job mode. */
function Outputs({ machineId, workbenches, index }: { machineId: string; workbenches: WorkbenchesApi; index: number }) {
  const entry = useLinkEntry(machineId, "", false, false);
  // This app's own Resume sets the outputs back before the job goes on: the switches read "Resuming".
  const state = entry.busy === "resume" ? RESUMING : (entry.status?.state.name ?? "");
  const view = workbenches.machines.outputsView(machineId, addonsAnswer(entry.addons), state, pinsAnswer(entry.addons));
  // The group leaves with the link; the failure of a write that was on its way outlives it.
  // The act of the last write, so a failure that comes later (also after the group left) leads with its words.
  const [verb, setVerb] = useState("Not saved");
  const lost = lostOutputsWrite(workbenches.machines.configWrite(machineId), verb);
  if (view === null) {
    return lost === null ? null : (
      <p role="alert" className="mt-2 flex items-start gap-1 text-xs text-[var(--destructive)]">
        <CircleAlert size={12} aria-hidden className="mt-0.5 shrink-0" />
        {lost}
      </p>
    );
  }
  return (
    <OutputsGroup
      view={view}
      index={index}
      verb={verb}
      setVerb={setVerb}
      api={{
        edit: (command) => workbenches.machines.outputsEdit(machineId, command),
        setOutput: (output, value) => workbenches.machines.setOutput(machineId, output, value),
      }}
    />
  );
}
