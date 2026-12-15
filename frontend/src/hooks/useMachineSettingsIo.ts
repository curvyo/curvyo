// The Machine pane's reads and writes of the controller's settings, shared by the Settings and the
// Set up tab (`specs/3q0n-machine-setup-and-jog` slices 1 and 1b): the host calls, and what the
// session is told about them. Nothing is written but by `write`, which the press of Write calls.
import { useState } from "react";

import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import {
  type SettingsReadAnswer,
  type WriteAnswer,
  fileName,
  readFailure,
  writeFailure,
} from "@/lib/machineSettingsView";
import { invoke } from "@/platform/host";

export interface SettingsIo {
  /** Runs `command` on the session and draws again. */
  send: <T>(command: Parameters<WorkbenchesApi["machines"]["withSession"]>[0]) => T | undefined;
  read: () => Promise<void>;
  /** Sends the rows of `request` (the session's `{"rows":[..]}`) to the controller. */
  write: (request: "settings" | "setup") => Promise<void>;
  /** Write on a file source opens the diff; false when the table is not a file or nothing changed. */
  review: () => boolean;
  closeReview: () => void;
  load: () => Promise<void>;
  save: () => Promise<void>;
}

export function useMachineSettingsIo(profileId: string, name: string, address: string, workbenches: WorkbenchesApi): SettingsIo {
  const machines = workbenches.machines;
  const [, bump] = useState(0);
  const send = <T,>(command: Parameters<typeof machines.withSession>[0]): T | undefined => {
    const result = machines.withSession(command) as T | undefined;
    bump((n) => n + 1);
    return result;
  };
  const read = async () => {
    send((s) => s.machine_settings_busy(profileId, "reading"));
    const answer = await invoke<SettingsReadAnswer>("connector_read_settings", { profileId, address }).catch(
      (): SettingsReadAnswer => ({ kind: "failed", message: "" }),
    );
    if (answer.kind === "read") {
      send((s) =>
        s.machine_settings_take_read(
          profileId,
          JSON.stringify({
            settings: answer.settings,
            table: answer.table ?? {},
            locks: answer.locks ?? [],
            source: answer.source ?? "grbl",
            file: answer.file ?? null,
            cause: answer.cause ?? null,
            notes: answer.notes ?? [],
          }),
          Date.now(),
        ),
      );
    } else {
      send((s) => s.machine_settings_failed(profileId, readFailure(answer) ?? ""));
    }
  };
  const write = async (which: "settings" | "setup") => {
    const text = machines.withSession((s) =>
      which === "setup" ? s.machine_setup_write_request(profileId) : s.machine_settings_write_request(profileId),
    );
    const request = JSON.parse(text ?? "{}") as { rows?: unknown[]; file_base?: string };
    if (!request.rows) return;
    send((s) => s.machine_settings_busy(profileId, "writing"));
    const answer = await invoke<WriteAnswer>("connector_write_settings", {
      profileId,
      address,
      rows: request.rows,
      fileBase: request.file_base ?? null,
    }).catch((): WriteAnswer => ({ kind: "failed", message: "" }));
    if (answer.kind === "written") {
      send((s) =>
        s.machine_settings_take_written(
          profileId,
          JSON.stringify({ results: answer.results, table: answer.table, file: answer.file ?? null }),
          Date.now(),
        ),
      );
    } else {
      send((s) => s.machine_settings_failed(profileId, writeFailure(answer) ?? ""));
    }
  };
  const load = async () => {
    let failed = false;
    const picked = await invoke<{ name: string; text: string } | null>("pick_settings_file").catch(() => {
      failed = true;
      return null;
    });
    if (failed) {
      send((s) => s.machine_settings_failed(profileId, "The file could not be read."));
      return;
    }
    if (picked === null) return;
    const answer = JSON.parse(send<string>((s) => s.machine_settings_load(profileId, picked.text)) ?? "{}") as { error?: string };
    if (answer.error) {
      const reason = answer.error.charAt(0).toLowerCase() + answer.error.slice(1);
      send((s) => s.machine_settings_failed(profileId, `${picked.name}: ${reason}`));
    }
  };
  const save = async () => {
    const text = machines.withSession((s) => s.machine_settings_save_text(profileId)) ?? "";
    if (text === "") return;
    await invoke<boolean>("save_settings_file", { text, suggestedName: fileName(name) }).catch(() => {
      send((s) => s.machine_settings_failed(profileId, "The file could not be saved."));
    });
  };
  const review = () => send<boolean>((s) => s.machine_settings_review_open(profileId)) === true;
  const closeReview = () => void send((s) => s.machine_settings_review_close(profileId));
  return { send, read, write, review, closeReview, load, save };
}
