import { useCallback, useRef } from "react";

import type { JobExportEditor } from "@/hooks/useJobExport";
import { listFull } from "@/lib/jobList";
import { linkStore } from "@/hooks/useLinkEntry";
import { type LinkEntry } from "@/lib/connectorLink";
import { addonsAnswer } from "@/lib/addonsView";
import { canonicalOf } from "@/lib/sendCanonical";
import { controllerWord } from "@/lib/connectorText";
import { flushMaterialWrites } from "@/lib/materialsFile";
import { parseExportNotice } from "@/lib/outputText";

/** What the Output group uses of Send to machine. */
export interface SendApi {
  /** Send to machine: builds the job from the page as it is now and sends it; with `start` the
   * host also starts it on a free machine (`specs/0134`). */
  press: (start: boolean) => Promise<void>;
  /** Tells the session how this app stands to the page's connector (`set_send_link`). */
  applyLink: (profileId: string, spelling: string) => void;
  /** Tells the session the connector's last status (`set_send_machine`) and its controller's
   * dialect and mode (`set_send_controller`, `specs/0159` criterion 95). */
  applyMachine: (entry: LinkEntry) => void;
  /** Whether a press now also starts: the session's rule over the link store's latest status of
   * `profileId`, read at the press (`0134` UX P4). */
  willStart: (profileId: string) => boolean;
  /** Tells the session the profiles bound to an enrolled connector (`set_cloud_bound`,
   * `specs/yccg-cloud` ux-notes 22.5): a JSON object of profile id to machine room. */
  applyCloudBound: (json: string) => void;
}

/** The state spelling and controller word `set_send_machine` takes; no status while the
 * connection is lost (UX notes section 3: "Connection lost" only sends). */
/** The dialect keys as the session takes them: `""` while unknown (an older connector), `none` for
 * a controller that takes no job (the key list is there and empty), else the keys joined by commas. */
function keysOf(keys: string[] | null | undefined): string {
  if (keys === null || keys === undefined) return "";
  return keys.length === 0 ? "none" : keys.join(",");
}

/** What `set_send_s_max` takes: `none` when the controller reported settings with no `S` maximum
 * (`specs/bkdk` S1b-C21), else `""` (a number, or settings not read yet). */
function sMaxOf(entry: LinkEntry): string {
  const settings = entry.controller?.settings;
  return settings !== undefined && settings !== null && (settings.s_max === null || settings.s_max === undefined) ? "none" : "";
}

function machineOf(entry: LinkEntry): [string, string] {
  const status = entry.lost ? null : entry.status;
  // A full job list greys Send with its cause (`specs/0132` UX notes J10).
  if (status !== null && listFull(entry.jobList)) return ["ListFull", ""];
  return [status?.state.name ?? "", controllerWord(status) ?? ""];
}

/**
 * Send to machine (`specs/0125-send-to-machine`): the session builds the job and decides whether
 * Send is enabled; the host sends it and follows it by its id; only when the connector has
 * accepted it is the page committed as lasered, once. The Output group reads the connector from
 * the page's link store while it is shown and gives its link to the session through `applyLink`.
 */
export function useSendJob(editor: JobExportEditor): SendApi {
  const { getSession, sync, showHistoryNotice } = editor;
  const told = useRef("");
  const applyLink = useCallback(
    (profileId: string, spelling: string) => {
      const wanted = `${profileId}|${spelling}`;
      const session = getSession();
      if (!session || told.current === wanted) return;
      told.current = wanted;
      session.set_send_link(spelling);
      sync();
    },
    [getSession, sync],
  );

  const toldMachine = useRef("");
  const applyMachine = useCallback(
    (entry: LinkEntry) => {
      const [state, word] = machineOf(entry);
      const dialect = entry.controller?.dialect ?? "";
      const mode = entry.controller?.mode ?? "";
      const keys = keysOf(entry.controller?.dialect_keys);
      const name = entry.controller?.name ?? "";
      const addons = addonsAnswer(entry.addons);
      const sMax = sMaxOf(entry);
      const canonical = canonicalOf(entry);
      const told = `${state}|${word}|${dialect}|${mode}|${keys}|${name}|${addons}|${sMax}|${canonical}`;
      const session = getSession();
      if (!session || toldMachine.current === told) return;
      toldMachine.current = told;
      session.set_send_machine(state, word);
      session.set_send_controller(dialect, mode);
      session.set_send_dialect_keys(keys);
      session.set_send_controller_name(name);
      session.set_send_s_max(sMax);
      session.set_send_canonical(canonical);
      session.set_connector_addons(addons);
      sync();
    },
    [getSession, sync],
  );
  const willStart = useCallback(
    (profileId: string) => {
      const session = getSession();
      if (!session) return false;
      const entry = linkStore.get(profileId);
      const [state, word] = machineOf(entry);
      const dialect = entry.controller?.dialect ?? "";
      const mode = entry.controller?.mode ?? "";
      const keys = keysOf(entry.controller?.dialect_keys);
      const name = entry.controller?.name ?? "";
      const addons = addonsAnswer(entry.addons);
      const sMax = sMaxOf(entry);
      const canonical = canonicalOf(entry);
      toldMachine.current = `${state}|${word}|${dialect}|${mode}|${keys}|${name}|${addons}|${sMax}|${canonical}`;
      session.set_send_machine(state, word);
      session.set_send_controller(dialect, mode);
      session.set_send_dialect_keys(keys);
      session.set_send_controller_name(name);
      session.set_send_s_max(sMax);
      session.set_send_canonical(canonical);
      session.set_connector_addons(addons);
      const starts = session.send_will_start();
      sync();
      return starts;
    },
    [getSession, sync],
  );

  const press = useCallback(async (start: boolean) => {
    const session = getSession();
    if (!session) return;
    const job = session.send_job();
    if (!job) return;
    const { bytes, name, profile_id: profile, address: to, token, dialect, mode, step_um: stepUm, plan_json: planJson, map_json: mapJson, tools_json: toolsJson } = job;
    sync();
    await linkStore.sendPage(profile, to, { token, name, bytes, start, dialect, mode: mode ?? null, stepUm: stepUm ?? null, changePlan: planJson ? JSON.parse(planJson) : null, jobMap: mapJson ? JSON.parse(mapJson) : null, tools: toolsJson ? JSON.parse(toolsJson) : null }, (accepted) => {
      const now = getSession();
      if (!now) return;
      if (accepted) {
        const notice = parseExportNotice(now.send_job_done(token, Date.now()));
        void flushMaterialWrites(now, sync);
        if (notice) showHistoryNotice(notice.text, notice.ms);
      } else {
        now.send_job_failed(token);
      }
      sync();
    }, () => {
      getSession()?.send_job_timed_out(token);
      sync();
    });
  }, [getSession, sync, showHistoryNotice]);
  const toldBound = useRef("");
  const applyCloudBound = useCallback(
    (json: string) => {
      const session = getSession();
      if (!session || toldBound.current === json) return;
      toldBound.current = json;
      session.set_cloud_bound(json);
      sync();
    },
    [getSession, sync],
  );
  return { press, applyLink, applyMachine, willStart, applyCloudBound };
}
