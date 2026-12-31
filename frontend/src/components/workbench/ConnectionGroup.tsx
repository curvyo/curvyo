/**
 * The Connection group of a machine's body in the Machines tab: which connector drives it, the
 * connector's program and what the connector says.
 */
import { useRef, useState, useSyncExternalStore } from "react";

import { EntryField } from "@/components/panel/EntryField";
import { SECTION_HEADING } from "@/components/ui/looks";
import { ConnectorAddons } from "@/components/workbench/ConnectorAddons";
import { ConnectorConfigRow } from "@/components/workbench/ConnectorConfigRow";
import { ConnectorFind } from "@/components/workbench/ConnectorFind";
import { ConnectorGroup } from "@/components/workbench/ConnectorGroup";
import { ConnectorMachinePick } from "@/components/workbench/ConnectorMachinePick";
import { ConnectorPick } from "@/components/workbench/ConnectorPick";
import { ConnectorProgram } from "@/components/workbench/ConnectorProgram";
import { linkStore, useAddonsSlot } from "@/hooks/useLinkEntry";
import { useLocalStatus } from "@/hooks/useLocalStatus";
import { useMachinePickView } from "@/hooks/useMachinePickView";
import { type PickRequest } from "@/hooks/usePickedTest";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { boundRoom, connectorsStore, inCloudGroup } from "@/lib/cloudConnectors";
import { canFind } from "@/lib/connectorDiscover";
import { isThisComputer, kindOfFamily } from "@/lib/connectorLaunch";
import { type ListControls, addressFacts } from "@/lib/connectorListRows";
import { profileFacts } from "@/lib/connectorProfiles";
import { connectorKey, profilesOn } from "@/lib/connectorViews";
import type { MachineConnection, MachineRow } from "@/lib/machinesView";
import { PLATFORM, isTauri } from "@/platform/host";
import { connector_list_controls } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The Connection group of a maker's laser (`0064`, UX unify 4.2): a library write on commit,
 * no undo step; the Connector program group (`0169`), which stands where the Controller port and
 * Baud rate rows stood (the stored values are kept and seed its first form), and the connector's
 * state under it. */
export function ConnectionGroup({
  row,
  family,
  connection,
  onCommit,
  workbenches,
}: {
  row: MachineRow;
  family: string;
  connection: MachineConnection;
  workbenches: WorkbenchesApi;
  onCommit: (address: string, port: string, baud: number) => string;
}) {
  const [notice, setNotice] = useState("");
  // The address of a picked "not set up yet" row, handed once to the Connector group.
  const [pick, setPick] = useState<PickRequest | null>(null);
  const picks = useRef(0);
  const addons = useAddonsSlot(row.id);
  const profiles = workbenches.machines.view ? profileFacts(workbenches.machines.view, connectorsStore.get()) : [];
  const thisComputer = connection.connector_address.trim() !== "" && isThisComputer(connection.connector_address);
  const local = useLocalStatus(thisComputer);
  const picked = useMachinePickView(row.id, profiles, local);
  const own = profiles.find((p) => p.id === row.id);
  const together = own === undefined ? [] : profilesOn(connectorKey(own), profiles);
  // A new machine from the pick (`specs/0177` ux-notes 5.2): only where the list could take one too.
  const listed = picked?.listed ?? [];
  const facts = addressFacts(linkStore.get(row.id), local);
  const list = JSON.parse(connector_list_controls(JSON.stringify(listed), JSON.stringify(facts))) as ListControls;
  const add =
    isTauri && list.add && list.addCause === undefined
      ? {
          place: thisComputer ? ("here" as const) : { profileId: row.id, address: connection.connector_address.trim() },
          names: listed.map((m) => m.name),
          kind: kindOfFamily(family),
          on: together.map((p) => p.id),
        }
      : null;
  // A machine bound through the cloud is picked in the Connector pick (`specs/0177` ux-notes 5.3).
  const machinePick = picked?.view.shown && !(inCloudGroup() && boundRoom(row.id) !== "") ? (
    <ConnectorMachinePick
      view={picked.view}
      profileId={row.id}
      profile={row.name}
      connector={picked.connector}
      held={picked.held}
      add={add}
      onPick={(machine) => workbenches.machines.setConnectorMachine(row.id, machine)}
    />
  ) : undefined;
  const unbound = picked?.view.unbound ?? false;
  const shared = together.length > 1;
  // A machine bound to a cloud connector hides its address and program rows; the address keeps
  // its value (ux-notes 22.5).
  useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const cloudBound = inCloudGroup() && boundRoom(row.id) !== "";
  const { connector_address: address, controller_port: port, baud_rate: baud } = connection;
  const commit = (a: string, p: string, b: number) => {
    setNotice(onCommit(a, p, b));
    return "committed" as const;
  };
  const addressField = (width: number) => (
    <EntryField
      label="Connector address"
      prefix="Connector"
      shown={address}
      mixed={false}
      width={width}
      align="left"
      inputMode="text"
      onSubmit={(text) => commit(text, port, baud)}
      messages={{}}
      onReturnFocus={() => {}}
      commitOnBlur
    />
  );
  return (
    <section aria-label="Connection" className="mt-1 flex flex-col gap-2">
      <h3 className={SECTION_HEADING}>Connection</h3>
      <ConnectorPick
        profileId={row.id}
        machine={row.name}
        machineId={connection.machine_id}
        onMachine={(machine) => workbenches.machines.setConnectorMachine(row.id, machine)}
      />
      {cloudBound ? null : canFind(isTauri, PLATFORM) ? (
        <ConnectorFind
          field={addressField(196)}
          onPick={(next, test) => {
            commit(next, port, baud);
            if (test) setPick({ address: next, id: ++picks.current });
          }}
        />
      ) : (
        addressField(228)
      )}
      {cloudBound ? null : (
      <ConnectorProgram
        profileId={row.id}
        profileName={row.name}
        address={address.trim()}
        stored={{ port, baud }}
        family={family}
        onAddress={(next) => commit(next, port, baud)}
        machineId={connection.machine_id}
        pick={machinePick}
        unbound={unbound}
        onStarted={workbenches.machines.followLocalPort}
      />
      )}
      {notice ? <p className="text-[11px] text-[var(--panel-muted-fg)]">{notice}</p> : null}
      <ConnectorGroup
        profileId={row.id}
        address={cloudBound && address.trim() === "" ? `cloud:${boundRoom(row.id)}` : address.trim()}
        machine={{ name: row.name, family }}
        pick={pick}
        onPickTaken={() => setPick(null)}
        machineId={connection.machine_id}
        machinePick={machinePick}
        unbound={unbound}
        shared={shared}
      />
      {unbound ? null : (
        <>
          <ConnectorConfigRow machineId={row.id} workbenches={workbenches} />
          <ConnectorAddons addons={addons} usesHook={row.addons?.air_pump?.drive === "hook"} />
        </>
      )}
    </section>
  );
}
