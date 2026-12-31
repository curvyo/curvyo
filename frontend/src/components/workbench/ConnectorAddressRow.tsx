/**
 * The row of a connector this app reaches by address, or of this computer's (`specs/0177`
 * ux-notes 2): its state line, its machines, what the pairing says of it.
 */
import { type ProfileFacts, connectorDisplayName } from "@/lib/connectorViews";
import { useEffect, useRef } from "react";

import { type ConnectorActs, ConnectorMachines } from "@/components/workbench/ConnectorMachines";
import { ConnectorShell, type RowLine } from "@/components/workbench/ConnectorShell";
import { ForgetPairingRow } from "@/components/workbench/ForgetPairingRow";
import { machinesLine } from "@/components/workbench/connectorRows";
import { linkStore } from "@/hooks/useLinkEntry";
import type { LinkEntry } from "@/lib/connectorLink";
import { errorLine, fingerprintLines } from "@/lib/connectorText";
import { DEFAULT_LISTEN_PORT, type HostSettings, type LocalView } from "@/lib/connectorLaunch";
import type { ConnectorPlace } from "@/lib/connectorListEdit";
import { addressFacts, machinesOf, runsHere } from "@/lib/connectorListRows";
import { invoke } from "@/platform/host";
import { connector_cloud_word } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How often a connector that no standing connection reports is read while its row is open. */
const REREAD_MS = 5000;

export interface AddressConnector {
  key: string;
  /** The profile the connector is read through and its address. */
  profileId: string;
  address: string;
  /** The profile holds a machine the connector lists, so its watcher reports changes. */
  watched: boolean;
  thisComputer: boolean;
  /** This computer's file and process, `null` for another computer. */
  local: LocalView | null;
  entry: LinkEntry;
  /** The profiles on it. */
  profiles: readonly ProfileFacts[];
}

/** Where an edit of its list goes. */
export const placeOf = (connector: AddressConnector): ConnectorPlace =>
  connector.thisComputer ? "here" : { profileId: connector.profileId, address: connector.address };

const running = (local: LocalView | null) => local === null || runsHere(local);

function lineOf(connector: AddressConnector): RowLine {
  const { entry, local, thisComputer, address } = connector;
  const place = thisComputer ? "This computer" : address;
  const plain = (text: string): RowLine => ({ text, failure: false, reachable: false });
  if (entry.keyChanged !== null) return { text: "This connector's key changed", failure: true, reachable: false };
  if (!running(local)) return plain(`${place} · Not running`);
  if (entry.readError?.kind === "protocolMismatch") return { ...errorLine(entry.readError), reachable: false };
  if (entry.live && entry.machines !== null) return { ...machinesLine(place, entry.machines), reachable: true };
  // This computer's connector runs, so a list of an earlier connection is no lost one.
  if (entry.reading || (local !== null && entry.machines !== null && entry.readError === null)) return plain("Connecting...");
  if (entry.readError !== null || entry.machines !== null) return plain(entry.machines !== null ? "Connection lost" : "Offline");
  return plain(place);
}

/** Reads the entry of an open row again and again while no standing connection keeps it: it would
 * show a state that no longer is. */
export function useFreshEntry(connector: AddressConnector | null, open: boolean): void {
  const reads = connector?.entry.reading ?? false;
  const stale =
    connector !== null && open && connector.entry.paired !== null && running(connector.local) && (!connector.entry.live || !connector.watched);
  const profileId = connector?.profileId ?? "";
  const address = connector?.address ?? "";
  const reading = useRef(reads);
  useEffect(() => {
    reading.current = reads;
  }, [reads]);
  useEffect(() => {
    if (!stale) return undefined;
    const read = () => {
      if (!reading.current) void linkStore.read(profileId, address);
    };
    const timer = window.setInterval(read, REREAD_MS);
    return () => window.clearInterval(timer);
  }, [stale, profileId, address]);
}

/** The address of this computer's connector: the port it uses, or the file's while it is stopped. */
async function addressHere(local: LocalView): Promise<string> {
  const port = local.status.port ?? (await invoke<HostSettings | null>("connector_local_settings", { profileId: "" }).catch((): null => null))?.listenPort;
  return `127.0.0.1:${port ?? DEFAULT_LISTEN_PORT}`;
}

export function ConnectorAddressRow({
  connector,
  open,
  onToggle,
  acts,
}: {
  connector: AddressConnector;
  open: boolean;
  onToggle: (next: boolean) => void;
  acts: ConnectorActs;
}) {
  const { entry, local, profileId, address } = connector;
  const name = connectorDisplayName(entry.paired?.connectorName, local?.name, address);
  const line = lineOf(connector);
  useFreshEntry(connector, open);
  const key = entry.paired?.fingerprint;
  return (
    <ConnectorShell name={name} line={line} open={open} onToggle={onToggle}>
      <ConnectorMachines
        connector={name}
        listKey={connector.key}
        place={placeOf(connector)}
        machines={machinesOf(connector)}
        facts={addressFacts(entry, local)}
        profiles={connector.profiles}
        acts={acts}
        onAddMine={(machine) => {
          if (local === null) acts.addMine(machine, address, "");
          else void addressHere(local).then((here) => acts.addMine(machine, here, ""));
        }}
      />
      <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-2 gap-y-1 text-xs">
        {entry.session?.ownerLabel ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{connector_cloud_word("label-belongs-to")}</dt>
            <dd className="m-0">{entry.session.ownerLabel}</dd>
          </>
        ) : null}
        {entry.session ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{connector_cloud_word("label-this-app")}</dt>
            <dd className="m-0">{connector_cloud_word(entry.session.role === "Owner" ? "role-owner" : "role-member")}</dd>
          </>
        ) : null}
        {key ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{connector_cloud_word("label-key")}</dt>
            <dd className="m-0 select-text font-mono">
              {fingerprintLines(key)[0]}
              <br />
              {fingerprintLines(key)[1]}
            </dd>
          </>
        ) : null}
      </dl>
      {entry.paired !== null && !connector.thisComputer ? (
        <ForgetPairingRow connector={name} profileId={profileId} all={connector.profiles.map((p) => p.id)} />
      ) : null}
    </ConnectorShell>
  );
}
