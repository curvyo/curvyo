// The core's rows of a connector's machines as the page draws them (`specs/0177` ux-notes 2).
import type { MachineRowView } from "@/lib/machineRows";
import { connector_machine_rows, connector_machines_line } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The rows of `machines` (a `Machines` list, or the file's entries without a state). */
export function machineRows(machines: readonly object[]): MachineRowView[] {
  return JSON.parse(connector_machine_rows(JSON.stringify(machines))) as MachineRowView[];
}

/** Line 2 of a reachable connector: "`<place>` · 3 machines". */
export function machinesLine(place: string, machines: readonly object[]): { text: string; failure: boolean } {
  return JSON.parse(connector_machines_line(place, JSON.stringify(machines))) as { text: string; failure: boolean };
}
