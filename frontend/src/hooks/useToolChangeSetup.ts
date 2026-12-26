// The Set up tab's tool-change steps (`specs/3q0n-machine-setup-and-jog` slice 7, S7-C24): the
// maker's answers, kept per profile while the app runs (the Jog tab beside the steps moves the
// head and may unmount them), checked by the session field by field and written once.
import { useCallback, useEffect, useState } from "react";

import type { SettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { type ConfigWrite, type StoreStage, nextStoreStage } from "@/lib/machineConfigLink";
import { type ChangeDraft, type ChangeStepId, changeAnswered, draftOfStored, sessionDraft } from "@/lib/toolChangeSetup";

/** What the session says of the steps. */
interface Facts {
  available: boolean;
  stored: Record<string, unknown> | null;
  min: [number, number, number];
  max: [number, number, number];
  /** The travel is the controller's read `$130` to `$132`. */
  read: boolean;
  /** The dialect runs `T<n> M6` as its own changer (grblHAL): the macro may be picked. */
  controller_macro: boolean;
  /** Why the steps do not write (the connector holds another setup, or one this Curvyo cannot
   * read), in the words of the rows' lock; `null` where they write (`specs/bkdk` S1b-C14). */
  lock: string | null;
  /** The connector's answer to the description's write: on its way, refused, or another owner was first. */
  write: ConfigWrite | null;
}

/** A refusal of an answered field: the field's name and the session's words (S7-C4). */
export interface Refusal {
  field: string;
  message: string;
}

interface Resolved {
  draft?: Record<string, unknown>;
  error?: Refusal | null;
}

const kept = new Map<string, { draft: ChangeDraft; skipped: ChangeStepId[] }>();

export interface ToolChangeSetup {
  facts: Facts | null;
  draft: ChangeDraft;
  /** The steps the maker skipped: "As today", nothing is written for them (UX 11.10). */
  skipped: ChangeStepId[];
  change: (patch: Partial<ChangeDraft>) => void;
  skip: (step: ChangeStepId) => void;
  unskip: (step: ChangeStepId) => void;
  /** The session's check of `next`: the refusal of an answered field, `null` when it holds. */
  refusal: (next: ChangeDraft) => Refusal | null;
  /** The guesses of "I don't know" for the scenario, the feed and the distance, taken. */
  guess: (next: ChangeDraft) => ChangeDraft;
  /** Writes the description once; the session's words, empty when it was stored (a moved machine:
   * handed to the connector, see `write`). */
  store: () => string;
  /** The write of the description to the connector, while it is on its way or after it failed. */
  write: ConfigWrite | null;
  /** A moved machine: `store` hands the description over and the connector answers later. */
  moved: boolean;
  /** Where that hand-over stands; the last step stays open until it is `stored`. */
  stage: StoreStage;
  /** The step's answers are all there. */
  answered: (step: ChangeStepId) => boolean;
}

export function useToolChangeSetup(profileId: string, io: SettingsIo, workbenches: WorkbenchesApi, enabled: boolean): ToolChangeSetup {
  const machines = workbenches.machines;
  const [version, setVersion] = useState(0);
  // Read on every render: the lock and the write follow the connector's answers, not the record.
  const facts = ((): Facts | null => {
    if (!enabled) return null;
    // A pure read: this runs while rendering, where nothing may sync or draw.
    try {
      const parsed = JSON.parse(machines.changeView(profileId) ?? "{}") as Facts;
      return parsed.available ? parsed : null;
    } catch {
      return null;
    }
  })();
  // `version` re-reads the record after a store.
  void version;
  const moved = machines.configView(profileId)?.standing === "moved";
  // A moved machine's description goes to the connector: the draft stays until it is stored.
  const [stage, setStage] = useState<StoreStage>("idle");
  const write = facts?.write ?? null;
  const [state, setState] = useState(() => kept.get(profileId) ?? { draft: draftOfStored(facts?.stored ?? null), skipped: [] as ChangeStepId[] });
  const put = useCallback(
    (next: { draft: ChangeDraft; skipped: ChangeStepId[] }) => {
      kept.set(profileId, next);
      setState(next);
    },
    [profileId],
  );
  useEffect(() => {
    const next = nextStoreStage(stage, write);
    if (next === stage) return;
    setStage(next);
    if (next === "stored") {
      kept.delete(profileId);
      setVersion((v) => v + 1);
    }
  }, [stage, write, profileId]);
  const resolve = (next: ChangeDraft): Resolved => {
    const text = machines.changeResolve(profileId, JSON.stringify(sessionDraft(next, true)));
    try {
      return JSON.parse(text ?? "{}") as Resolved;
    } catch {
      return {};
    }
  };
  return {
    facts,
    draft: state.draft,
    skipped: state.skipped,
    change: (patch) => put({ ...state, draft: { ...state.draft, ...patch } }),
    skip: (step) => put({ ...state, skipped: [...state.skipped.filter((s) => s !== step), step] }),
    unskip: (step) => put({ ...state, skipped: state.skipped.filter((s) => s !== step) }),
    refusal: (next) => resolve(next).error ?? null,
    guess: (next) => {
      const g = resolve(next).draft as { scenario?: ChangeDraft["scenario"]; feed?: number; max?: number } | undefined;
      return g === undefined ? next : { ...next, scenario: g.scenario ?? next.scenario, feed: g.feed ?? next.feed, max: g.max ?? next.max };
    },
    store: () => {
      const text = JSON.stringify(sessionDraft(state.draft));
      const words = io.send<string>((s) => s.machine_change_store(profileId, text, Date.now()));
      if (words === "" && moved) {
        // The connector's answer ends the draft; a refusal keeps it (ux-notes 2.4).
        setStage("waiting");
        setVersion((v) => v + 1);
      } else if (words === "") {
        kept.delete(profileId);
        setVersion((v) => v + 1);
      }
      return words ?? "Not stored.";
    },
    answered: (step) => changeAnswered(step, state.draft),
    write,
    moved,
    stage,
  };
}
