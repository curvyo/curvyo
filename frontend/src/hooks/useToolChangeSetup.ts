// The Set up tab's tool-change steps (`specs/3q0n-machine-setup-and-jog` slice 7, S7-C24): the
// maker's answers, kept per profile while the app runs (the Jog tab beside the steps moves the
// head and may unmount them), checked by the session field by field and written once.
import { useCallback, useMemo, useState } from "react";

import type { SettingsIo } from "@/hooks/useMachineSettingsIo";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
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
  /** Writes the description once; the session's words, empty when it was stored. */
  store: () => string;
  /** The step's answers are all there. */
  answered: (step: ChangeStepId) => boolean;
}

export function useToolChangeSetup(profileId: string, io: SettingsIo, workbenches: WorkbenchesApi, enabled: boolean): ToolChangeSetup {
  const machines = workbenches.machines;
  const [version, setVersion] = useState(0);
  const facts = useMemo<Facts | null>(() => {
    if (!enabled) return null;
    // A pure read: this runs while rendering, where nothing may sync or draw.
    const text = machines.changeView(profileId);
    try {
      const parsed = JSON.parse(text ?? "{}") as Facts;
      return parsed.available ? parsed : null;
    } catch {
      return null;
    }
    // `version` re-reads the record after a store.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [profileId, enabled, version]);
  const [state, setState] = useState(() => kept.get(profileId) ?? { draft: draftOfStored(facts?.stored ?? null), skipped: [] as ChangeStepId[] });
  const put = useCallback(
    (next: { draft: ChangeDraft; skipped: ChangeStepId[] }) => {
      kept.set(profileId, next);
      setState(next);
    },
    [profileId],
  );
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
      if (words === "") {
        kept.delete(profileId);
        setVersion((v) => v + 1);
      }
      return words ?? "Not stored.";
    },
    answered: (step) => changeAnswered(step, state.draft),
  };
}
