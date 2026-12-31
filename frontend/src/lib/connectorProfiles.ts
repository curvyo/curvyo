// What the machines view and the enrolled connectors say of each profile's connector
// (`specs/0177`), for the Connectors section and the Machine pick.
import type { ProfileFacts } from "./connectorViews.ts";
import type { MachinesView } from "./machinesView.ts";

export function profileFacts(view: MachinesView, enrolled: readonly { room: string; profiles: string[] }[]): ProfileFacts[] {
  return view.sections
    .flatMap((section) => section.rows)
    .filter((row) => !row.builtin)
    .map((row) => ({
      id: row.id,
      name: row.name,
      address: row.connection?.connector_address.trim() ?? "",
      machineId: row.connection?.machine_id ?? null,
      room: enrolled.find((e) => e.profiles.includes(row.id))?.room ?? "",
    }));
}
