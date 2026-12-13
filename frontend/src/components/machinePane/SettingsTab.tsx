// The Machine pane's Settings tab (`specs/3q0n-machine-setup-and-jog` slice 1, UX notes section 1):
// the controller's `$` table in groups that are always open, Read, Write, Load and Save, the
// changed rows, and a failure line. Nothing is written but by the press of Write; there is no
// notice after anything that worked.
import { Download, FolderOpen, Save, Upload } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { SettingRowView } from "@/components/machinePane/SettingRows";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { SECTION_HEADING } from "@/components/ui/looks";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  type SettingsReadAnswer,
  type SettingsView,
  type WriteAnswer,
  decodeSettingsView,
  fileName,
  footerText,
  linkJson,
  readFailure,
  writeFailure,
} from "@/lib/machineSettingsView";
import type { MachineRow } from "@/lib/machinesView";
import { invoke, isTauri } from "@/platform/host";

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
  footer: { read_at_ms: null, answered: 0, changed: 0 },
  failure: null,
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
  onReturnFocus,
}: {
  row: MachineRow;
  workbenches: WorkbenchesApi;
  narrow: boolean;
  byKey: boolean;
  onReturnFocus: () => void;
}) {
  const address = row.connection?.connector_address.trim() ?? "";
  const entry = useLinkEntry(row.id, address, isTauri && address !== "", true);
  const machines = workbenches.machines;
  const view = decodeSettingsView(machines.settingsView(row.id, linkJson(entry, isTauri))) ?? NO_VIEW;
  const [, bump] = useState(0);
  const read = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (byKey) read.current?.focus();
  }, [byKey]);

  const send = <T,>(command: Parameters<typeof machines.withSession>[0]): T | undefined => {
    const result = machines.withSession(command) as T | undefined;
    bump((n) => n + 1);
    return result;
  };
  const pressRead = async () => {
    if (!view.bar.read.enabled || view.bar.read.busy) return;
    send((s) => s.machine_settings_busy(row.id, "reading"));
    const answer = await invoke<SettingsReadAnswer>("connector_read_settings", { profileId: row.id, address }).catch(
      (): SettingsReadAnswer => ({ kind: "failed", message: "" }),
    );
    if (answer.kind === "read") {
      send((s) =>
        s.machine_settings_take_read(row.id, JSON.stringify({ settings: answer.settings, table: answer.table ?? {} }), Date.now()),
      );
    } else {
      send((s) => s.machine_settings_failed(row.id, readFailure(answer) ?? ""));
    }
  };
  const pressWrite = async () => {
    const write = view.bar.write;
    if (!write || !write.enabled || write.busy) return;
    const request = JSON.parse(machines.withSession((s) => s.machine_settings_write_request(row.id)) ?? "{}") as {
      rows?: unknown[];
    };
    if (!request.rows) return;
    send((s) => s.machine_settings_busy(row.id, "writing"));
    const answer = await invoke<WriteAnswer>("connector_write_settings", {
      profileId: row.id,
      address,
      rows: request.rows,
    }).catch((): WriteAnswer => ({ kind: "failed", message: "" }));
    if (answer.kind === "written") {
      send((s) =>
        s.machine_settings_take_written(row.id, JSON.stringify({ results: answer.results, table: answer.table }), Date.now()),
      );
    } else {
      send((s) => s.machine_settings_failed(row.id, writeFailure(answer) ?? ""));
    }
  };
  const pressLoad = async () => {
    let failed = false;
    const picked = await invoke<{ name: string; text: string } | null>("pick_settings_file").catch(() => {
      failed = true;
      return null;
    });
    if (failed) {
      send((s) => s.machine_settings_failed(row.id, "The file could not be read."));
      return;
    }
    if (picked === null) return;
    const answer = JSON.parse(send<string>((s) => s.machine_settings_load(row.id, picked.text)) ?? "{}") as { error?: string };
    if (answer.error) {
      const reason = answer.error.charAt(0).toLowerCase() + answer.error.slice(1);
      send((s) => s.machine_settings_failed(row.id, `${picked.name}: ${reason}`));
    }
  };
  const pressSave = async () => {
    if (!view.bar.save.enabled) return;
    const text = machines.withSession((s) => s.machine_settings_save_text(row.id)) ?? "";
    if (text === "") return;
    await invoke<boolean>("save_settings_file", { text, suggestedName: fileName(row.name) }).catch(() => {
      send((s) => s.machine_settings_failed(row.id, "The file could not be saved."));
    });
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
      {view.member ? (
        <p className="flex shrink-0 items-center gap-1 px-3 pt-2 text-xs text-[var(--panel-muted-fg)]">
          Only an owner changes machine settings.
        </p>
      ) : null}
      {failure ? (
        <div className="shrink-0 px-3 pt-2">
          <AlertLine>{failure}</AlertLine>
        </div>
      ) : null}
      <div
        role="region"
        aria-label="Machine settings table"
        tabIndex={0}
        className="min-h-0 flex-1 overflow-y-auto px-3 pb-3 outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-[var(--editor-accent)]"
      >
        {view.not_read ? (
          <p className="mt-6 text-center text-sm text-[var(--panel-muted-fg)]">Not read yet.</p>
        ) : (
          view.groups.map((group, index) => (
            <section
              key={group.name}
              aria-labelledby={`group-${index}`}
              className={index === 0 ? "" : "mt-2 border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pt-2"}
            >
              <h3
                id={`group-${index}`}
                className={`${SECTION_HEADING} sticky top-0 z-10 flex h-7 items-center gap-1.5 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--panel-bg)]`}
              >
                {group.name}
                <span className="text-[11px] font-normal text-[var(--panel-muted-fg)]">
                  {group.changed > 0 ? `${group.rows.length} · ${group.changed} changed` : group.rows.length}
                </span>
              </h3>
              <ul>
                {group.rows.map((r) => (
                  <SettingRowView key={r.key} row={r} narrow={narrow} commands={commands} />
                ))}
              </ul>
            </section>
          ))
        )}
      </div>
      <footer className="flex h-8 shrink-0 items-center border-t border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] px-3 text-xs text-[var(--panel-muted-fg)]">
        {footerText(view, bar.read.cause)}
      </footer>
    </div>
  );
}
