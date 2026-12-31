// The app's commands on a connector's machine list (`specs/0177` criteria 26 to 28 and 53): for
// this computer's connector the host decides between its file and the running program.
import type { HostSettings } from "@/lib/connectorLaunch";
import type { SetupAnswer } from "@/lib/connectorSetup";
import { invoke } from "@/platform/host";

/** Where a connector is reached: this computer, or a profile's pairing at an address. */
export type ConnectorPlace = "here" | { profileId: string; address: string };

/** One change of the list; an id is `null` only for the machine of a file that names none yet. */
export type ListChange =
  | { act: "add"; name: string; settings: HostSettings }
  | { act: "rename"; id: string | null; from: string; to: string }
  | { act: "remove"; id: string | null };

const failed = (): SetupAnswer => ({ kind: "failed", error: { kind: "other", message: "Connector error" } });

export function editList(place: ConnectorPlace, change: ListChange): Promise<SetupAnswer> {
  const sent =
    place === "here"
      ? invoke<SetupAnswer>("connector_local_list_edit", { change })
      : invoke<SetupAnswer>("connector_list_edit", { ...place, change });
  return sent.catch(failed);
}

/** The serial ports of the connector's computer and the devices its machines drive already. */
export function readDevices(place: ConnectorPlace): Promise<SetupAnswer> {
  const sent =
    place === "here"
      ? invoke<SetupAnswer>("connector_local_devices")
      : invoke<SetupAnswer>("connector_devices", { ...place });
  return sent.catch(failed);
}
