// Which device another machine of the connector drives already (`specs/0177` criterion 15), as the
// core says it for the ports and hosts of a form.
import type { UsedBy } from "@/lib/connectorLaunch";
import type { TakenDevice } from "@/lib/connectorSetup";
import { connector_used_by } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** For the form of the machine `own`, or of a new one with "". */
export function usedByOf(taken: readonly TakenDevice[], own: string): UsedBy {
  const devices = JSON.stringify(taken);
  return {
    port: (path) => (path === "" ? "" : connector_used_by(devices, own, path, undefined, 0)),
    network: (host, port) => (host.trim() === "" || !/^\d+$/.test(port.trim()) ? "" : connector_used_by(devices, own, "", host, Number(port))),
  };
}
