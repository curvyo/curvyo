// The edits of one connector's machine list from the app (`specs/0177` criteria 26 to 28): what is
// on its way, the refusal under a row, and the new list once the connector or its file has it.
import { useCallback, useState } from "react";

import { linkStore } from "@/hooks/useLinkEntry";
import { refreshLocalStatus } from "@/hooks/useLocalStatus";
import { withoutMachine } from "@/lib/connectorDraft";
import { type ConnectorPlace, type ListChange, editList } from "@/lib/connectorListEdit";
import { type ListedMachine, type SetupAnswer, failureText } from "@/lib/connectorSetup";
import type { MachineSummary } from "@/lib/connectorText";
import { readLocalDrafts, writeLocalDrafts } from "@/lib/localDrafts";

/** An act on the machine `id` that waits for its answer. */
export interface PendingEdit {
  id: string;
  act: "rename" | "remove";
  /** The new name, which the row shows meanwhile. */
  name?: string;
}

export interface MachineListEdit {
  pending: PendingEdit | null;
  failure: { id: string; text: string } | null;
  /** A new press in the list: the last refusal goes. */
  clear: () => void;
  rename: (machine: ListedMachine, name: string) => void;
  remove: (machine: ListedMachine) => void;
}

/** Why an edit was not taken; an owner who is one no longer reads the member's line. */
export function editFailure(answer: SetupAnswer): string {
  return failureText(answer) ?? "Only an owner changes the connector setup.";
}

/** Shows an edited list everywhere: in the entries of the `profiles` on the connector, and in what
 * is read of this computer's file. */
export async function tellList(place: ConnectorPlace, profiles: readonly string[], machines: readonly ListedMachine[] | null): Promise<void> {
  if (machines !== null && machines.length > 0 && machines.every((m) => m.state !== undefined)) {
    for (const id of profiles) linkStore.patch(id, { machines: machines as MachineSummary[] });
  } else if (machines?.length === 0) {
    for (const id of profiles) if (linkStore.get(id).live) linkStore.patch(id, { machines: [] });
  }
  if (place === "here") await refreshLocalStatus();
}

export function useMachineListEdit(place: ConnectorPlace | null, profiles: readonly string[]): MachineListEdit {
  const [pending, setPending] = useState<PendingEdit | null>(null);
  const [failure, setFailure] = useState<{ id: string; text: string } | null>(null);
  const run = useCallback(
    async (edit: PendingEdit, change: ListChange) => {
      if (place === null || pending !== null) return;
      setFailure(null);
      setPending(edit);
      const answer = await editList(place, change);
      if (answer.kind === "edited") {
        if (edit.act === "remove" && place === "here") writeLocalDrafts(withoutMachine(readLocalDrafts(), edit.id));
        await tellList(place, profiles, answer.machines);
      } else {
        setFailure({ id: edit.id, text: editFailure(answer) });
      }
      setPending(null);
    },
    [place, pending, profiles],
  );
  return {
    pending,
    failure,
    clear: () => setFailure(null),
    // The machine of a file of an older format has no id yet: it is the only one.
    rename: (machine, name) => void run({ id: machine.id, act: "rename", name }, { act: "rename", id: machine.id || null, from: machine.name, to: name }),
    remove: (machine) => void run({ id: machine.id, act: "remove" }, { act: "remove", id: machine.id || null }),
  };
}
