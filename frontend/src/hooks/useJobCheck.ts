// The check that closing the app raises while a job runs on the connector of this computer
// (`specs/0169` criterion 4, UX notes section 10): in the File tab's inline check slot, after the
// unsaved check. The connector program keeps running in every answer.
import { useCallback, useEffect, useRef, useState } from "react";

import type { DocumentPanelApi } from "@/hooks/useDocumentPanel";
import type { LocalJobApi } from "@/hooks/useLocalJob";
import type { PanelOpenApi } from "@/hooks/usePanelOpen";
import { connector_close_question } from "@/wasm-bindings/curvyo_editor_wasm.js";

export const JOB_CHECK_SENTENCE = "A job is running on the connector. Stop it before Curvyo closes?";
export const NOT_CONFIRMED_TEXT = "Could not confirm the machine stopped";

/** The built words on a one-machine connector, else the core's that name the machines. */
function questionOf(names: string[]): { sentence: string; stopLabel: string } {
  if (names.length === 0) return { sentence: JOB_CHECK_SENTENCE, stopLabel: "Stop job" };
  const { text, stop } = JSON.parse(connector_close_question(JSON.stringify(names))) as { text: string; stop: string };
  return { sentence: text, stopLabel: stop };
}

export interface JobCheck {
  /** Changes with every request, so the block starts over (the focus, the 400 ms guard). */
  id: number;
  /** The question and the stop button's word; with several machines they name them. */
  sentence: string;
  stopLabel: string;
  /** Stop job waits for the connector's answer. */
  stopping: boolean;
  /** Why the app stays open. */
  failure: string | null;
}

interface Deps {
  panelOpen: PanelOpenApi;
  panel: DocumentPanelApi;
  localJob?: LocalJobApi;
}

/** Raises the check; `quit` ends the app. */
export function useJobCheck(deps: Deps, quit: () => Promise<void>) {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const [check, setCheckState] = useState<JobCheck | null>(null);
  const checkRef = useRef<JobCheck | null>(null);
  const previous = useRef<{ tab: string; open: boolean } | null>(null);
  const counter = useRef(0);
  const setCheck = useCallback((next: JobCheck | null) => {
    checkRef.current = next;
    setCheckState(next);
  }, []);

  /** Shows the check when a job runs; `false` when none does and the app may close. */
  const raise = useCallback((): boolean => {
    const { panelOpen, panel, localJob } = depsRef.current;
    if (!localJob || localJob.current() === null) return false;
    const inFileTab = panelOpen.isOpen() && panel.view.activeTab === "file";
    if (checkRef.current === null) {
      previous.current = inFileTab ? null : { tab: panel.view.activeTab, open: panelOpen.isOpen() };
    }
    counter.current += 1;
    setCheck({ id: counter.current, ...questionOf(localJob.names()), stopping: false, failure: null });
    if (!inFileTab) {
      panelOpen.setOpen(true, false);
      panel.pressTab("file");
    }
    return true;
  }, [setCheck]);

  const cancel = useCallback(() => {
    if (checkRef.current === null) return;
    setCheck(null);
    const { panelOpen, panel } = depsRef.current;
    const back = previous.current;
    if (back) {
      if (!panel.pressTab(back.tab)) panel.pressTab("document");
      if (!back.open) panelOpen.setOpen(false, false);
    }
  }, [setCheck]);

  const keepRunning = useCallback(() => {
    if (checkRef.current === null) return;
    setCheck(null);
    void quit();
  }, [quit, setCheck]);

  const stopJob = useCallback(async () => {
    const shown = checkRef.current;
    const job = depsRef.current.localJob;
    if (shown === null || shown.stopping || !job) return;
    setCheck({ ...shown, stopping: true, failure: null });
    const stopped = await job.stop();
    if (checkRef.current?.id !== shown.id) return;
    if (stopped) {
      setCheck(null);
      await quit();
    } else {
      const left = job.names();
      const failure = left.length === 0 ? NOT_CONFIRMED_TEXT : `Could not confirm ${left.join(", ")} stopped`;
      setCheck({ ...shown, stopping: false, failure });
    }
  }, [quit, setCheck]);

  // The check lives in the File tab: leaving the tab drops it, the app stays open.
  const inFileTab = deps.panelOpen.open && deps.panel.view.activeTab === "file";
  useEffect(() => {
    if (check && !inFileTab) setCheck(null);
  }, [check, inFileTab, setCheck]);

  return { check, raise, cancel, keepRunning, stopJob };
}
