/**
 * The profile's Machine pick (`specs/0177` ux-notes 5): which of its connector's machines it
 * drives, only when there is something to choose, and the "Machine removed" line.
 */
import { CircleAlert, Plus } from "lucide-react";
import { useState } from "react";

import { InlinePickList, type PickRow } from "@/components/InlinePickList";
import { TEXT_BUTTON } from "@/components/workbench/ConnectorProgramRows";
import { MachineAddForm } from "@/components/workbench/MachineAddForm";
import { SMALL } from "@/components/workbench/machineStyles";
import { tellList } from "@/hooks/useMachineListEdit";
import type { MachineKind } from "@/lib/connectorLaunch";
import type { ConnectorPlace } from "@/lib/connectorListEdit";
import { type PickView, machinePickName } from "@/lib/machineRows";

/** The last row's id: no machine id has this form. */
const ADD = "add";

export function ConnectorMachinePick({
  view,
  profileId,
  profile,
  connector,
  held,
  add,
  onPick,
}: {
  view: PickView;
  profileId: string;
  /** The profile's name and its connector's, for the accessible name. */
  profile: string;
  connector: string;
  /** The machine it drives holds a job or moves: the footer would lose that job's Stop. */
  held: boolean;
  /** What a new machine starts with, for an owner who can change the setup now; else `null`. */
  add: { place: ConnectorPlace; names: readonly string[]; kind: MachineKind; on: readonly string[] } | null;
  onPick: (machine: string) => void;
}) {
  const [adding, setAdding] = useState(false);
  if (!view.shown) return null;
  // The trigger keeps the focus after a pick by keyboard, and takes it back from the form. Found by
  // this profile's name, not by a ref: a pick can draw the form around it afresh.
  const name = machinePickName(profileId);
  const toPick = () => requestAnimationFrame(() => document.querySelector<HTMLElement>(`[data-pick-list="${name}"]`)?.focus());
  const rows: PickRow[] = add === null ? view.rows : [...view.rows, { id: ADD, name: "Add machine…", detail: "", icon: Plus }];
  const chosen = view.label.slice("Machine: ".length);
  return (
    <div className="mt-2 flex flex-col gap-1">
      <InlinePickList
        label={view.label}
        ariaLabel={`Machine of ${profile} on ${connector}: ${chosen}`}
        labelFull={view.label}
        name={name}
        rows={rows}
        greyed={held ? "A job is running" : undefined}
        emptyNote={rows.length === 0 ? "No machines" : undefined}
        className={`${TEXT_BUTTON} w-[228px] justify-between`}
        onPick={(id) => {
          setAdding(id === ADD);
          if (id === ADD) return;
          onPick(id);
          toPick();
        }}
      />
      {adding && add !== null && !held ? (
        <MachineAddForm
          place={add.place}
          names={add.names}
          wanted={profile}
          kind={add.kind}
          onCancel={() => {
            setAdding(false);
            toPick();
          }}
          onAdded={(id, machines) =>
            void tellList(add.place, add.on, machines).then(() => {
              setAdding(false);
              if (id !== null) onPick(id);
              toPick();
            })
          }
        />
      ) : null}
      {view.removed ? (
        <p role="status" className="flex items-start gap-1 text-xs text-[var(--destructive)]">
          <CircleAlert {...SMALL} className="mt-0.5 shrink-0" />
          <span>Machine removed</span>
        </p>
      ) : null}
    </div>
  );
}
