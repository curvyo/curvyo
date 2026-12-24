// The device group's enrolled connectors for the Machines tab (`specs/yccg-cloud` plan D3.3,
// ux-notes 22.4, 22.5): the rows of `lib/cloudConnectors`, kept in step with the devices list's
// `machines` map, the path rule's LAN check on the desktop, and the bindings of machine profiles.
import { useEffect, useRef, useSyncExternalStore } from "react";

import { type ConnectorRow, type MachineEntry, connectorChannel, connectorsStore, lanCheck, pathOf, setBinder, setConnectors, setHeadsWriter, setRotation } from "@/lib/cloudConnectors";
import { type RotateAnswer, rotateOutcome, rotateThroughCloud } from "@/lib/connectorRotate";
import type { CloudGroupApi } from "@/lib/devicesApi";
import { linkStore } from "@/hooks/useLinkEntry";
import { invoke, isTauri } from "@/platform/host";
import { connector_cloud_word } from "@/wasm-bindings/curvyo_editor_wasm.js";

const unhex = (text: string): Uint8Array => new Uint8Array((text.match(/../g) ?? []).map((b) => parseInt(b, 16)));

export interface ConnectorsApi {
  /** This device is in a device group on a cloud (criterion 90: nothing shows otherwise). */
  inGroup: boolean;
  rows: ConnectorRow[];
  /** This device is an admin of its group: it may enrol (ux-notes 22.3). */
  owner: boolean;
  /** The group's cloud address. */
  server: string;
  /** Binds a profile to a connector's room, or to none (`""`). */
  bind: (profileId: string, room: string) => void;
  /** An owner's Remove of a connector (ux-notes 22.11). */
  remove: (room: string) => void;
  /** An owner's Rotate credentials (ux-notes 22.9): on the local network when a bound machine
   * goes that way, else through the cloud; the outcome lands on the row. */
  rotate: (room: string) => Promise<void>;
}

/** Rotates the connector of `row`: the host's `connector_rotate` for a machine on the LAN path
 * (it keeps the new pairing), else `Rotate` inside the channel. */
async function rotateRow(row: ConnectorRow, addressOf: (profileId: string) => string): Promise<void> {
  const lan = isTauri ? row.profiles.find((id) => pathOf(id) === "lan" && addressOf(id) !== "") : undefined;
  let answer: RotateAnswer;
  if (lan !== undefined) {
    const address = addressOf(lan);
    answer = await invoke<RotateAnswer>("connector_rotate", { profileId: lan, address }).catch(
      (): RotateAnswer => ({ kind: "failed", error: { kind: "state", message: "lost" } }),
    );
    // The trust block's Key row reads the new pin.
    if (answer.kind === "rotated") await linkStore.reread(lan, address);
  } else {
    const channel = connectorChannel(row.room);
    answer = channel ? await rotateThroughCloud(channel) : { kind: "failed", error: { kind: "state", message: "lost" } };
  }
  setRotation(row.room, rotateOutcome(answer, (k) => connector_cloud_word(k) || k));
}

/** The connectors of `cloud`'s group; `addressOf` gives a profile's LAN address on the desktop. */
export function useConnectors(cloud: CloudGroupApi | undefined, addressOf: (profileId: string) => string): ConnectorsApi {
  const rows = useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const group = cloud?.group() ?? null;
  const server = cloud?.server ?? "";
  const machines = group?.machines_json() ?? "[]";
  // The panel builds `cloud` and `addressOf` anew each render; the effect reads the latest.
  const latest = useRef({ cloud, addressOf });
  useEffect(() => {
    latest.current = { cloud, addressOf };
  });

  useEffect(() => {
    setBinder(group && server !== "" ? (profileId, room) => void group.bind_profile(profileId, room) : null);
    setHeadsWriter(group && server !== "" ? (room, headsJson) => group.set_machine_heads(room, headsJson) : null);
    return () => {
      setBinder(null);
      setHeadsWriter(null);
    };
  }, [group, server]);

  useEffect(() => {
    let live = true;
    void (async () => {
      const { cloud } = latest.current;
      if (!cloud || !group || server === "") {
        await setConnectors(null, [], null);
        return;
      }
      const keys = await cloud.keys("");
      if (!live || !keys) return;
      const list = JSON.parse(machines) as MachineEntry[];
      await setConnectors(
        { server, identity: unhex(keys.identity), clientName: group.own_name() || cloud.label() },
        list,
        isTauri ? lanCheck(invoke, (id) => latest.current.addressOf(id)) : null,
      );
    })();
    return () => {
      live = false;
    };
  }, [group, server, machines]);

  return {
    inGroup: group !== null && server !== "",
    rows,
    owner: group?.is_group_admin() ?? false,
    server,
    bind: (profileId, room) => void group?.bind_profile(profileId, room),
    remove: (room) => void group?.remove_machine(room),
    rotate: async (room) => {
      const row = rows.find((r) => r.room === room);
      if (row) await rotateRow(row, latest.current.addressOf);
    },
  };
}
