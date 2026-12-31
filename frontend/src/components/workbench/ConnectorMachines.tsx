/**
 * What a connector's open row shows of its machines (`specs/0177` ux-notes 2.3, 2.5): the list,
 * then the Machine button or the form it opens, or why there is none.
 */
import { Plus } from "lucide-react";
import { useMemo, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { ConnectorMachineList } from "@/components/workbench/ConnectorMachineList";
import { MachineAddForm } from "@/components/workbench/MachineAddForm";
import type { DeleteArm } from "@/hooks/useDeleteArm";
import { tellList, useMachineListEdit } from "@/hooks/useMachineListEdit";
import type { ConnectorPlace } from "@/lib/connectorListEdit";
import { type ListControls, type ListFacts, mineFacts } from "@/lib/connectorListRows";
import type { ListedMachine } from "@/lib/connectorSetup";
import type { ProfileFacts } from "@/lib/connectorViews";
import { connector_addable, connector_list_controls } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** What the Machines tab gives every connector row. */
export interface ConnectorActs {
  /** The tab's one armed trash. */
  arm: DeleteArm;
  /** The families that are switched on. */
  families: readonly string[];
  /** Makes a machine of the maker's own, bound to `machine`; reached at `address`, or by `room`. */
  addMine: (machine: ListedMachine, address: string, room: string) => void;
}

/** Which of `machines` are not in the maker's machines yet. */
function addableOf(machines: readonly ListedMachine[], on: readonly ProfileFacts[], families: readonly string[]): boolean[] {
  return JSON.parse(connector_addable(JSON.stringify(machines), JSON.stringify(mineFacts(on, families)))) as boolean[];
}

export function ConnectorMachines({
  connector,
  listKey,
  place,
  machines,
  facts,
  profiles,
  acts,
  onAddMine,
}: {
  connector: string;
  listKey: string;
  /** Where an edit goes, `null` where none can. */
  place: ConnectorPlace | null;
  machines: readonly ListedMachine[];
  facts: ListFacts;
  /** The profiles on this connector. */
  profiles: readonly ProfileFacts[];
  acts: ConnectorActs;
  onAddMine: (machine: ListedMachine) => void;
}) {
  const [adding, setAdding] = useState(false);
  const [focus, setFocus] = useState<string | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const ids = useMemo(() => profiles.map((p) => p.id), [profiles]);
  const edit = useMachineListEdit(place, ids);
  const controls = JSON.parse(connector_list_controls(JSON.stringify(machines), JSON.stringify(facts))) as ListControls;
  const cause = controls.addCause ?? null;
  const name = `Add machine to ${connector}`;
  const toButton = () => requestAnimationFrame(() => button.current?.focus());
  return (
    <>
      <ConnectorMachineList
        connector={connector}
        listKey={listKey}
        machines={machines}
        controls={controls}
        addable={addableOf(machines, profiles, acts.families)}
        onAddMine={onAddMine}
        edit={edit}
        arm={acts.arm}
        focus={focus}
        onFocused={() => setFocus(null)}
        onEmpty={toButton}
      />
      {controls.line === undefined ? null : <p className="text-xs text-[var(--panel-muted-fg)]">{controls.line}</p>}
      {adding && controls.add && place !== null ? (
        <MachineAddForm
          boxed
          place={place}
          names={machines.map((m) => m.name)}
          onCancel={() => {
            setAdding(false);
            toButton();
          }}
          onAdded={(id, list) =>
            void tellList(place, ids, list).then(() => {
              setAdding(false);
              setFocus(id);
            })
          }
        />
      ) : controls.add ? (
        <Button
          ref={button}
          icon={Plus}
          size="bar"
          className="w-fit"
          aria-label={name}
          aria-disabled={cause !== null || undefined}
          aria-description={cause ?? undefined}
          tooltip={
            <>
              <div>{name}</div>
              {cause === null ? null : <div className="text-muted-foreground">{cause}</div>}
            </>
          }
          onClick={() => {
            edit.clear();
            setAdding(true);
          }}
        >
          Machine
        </Button>
      ) : null}
    </>
  );
}
