// Which machine of its connector each profile speaks to (`specs/0177` MM13): the page's map from
// a profile to the machine id of its record, put on every connector command in one place
// (`platform/host.ts`), and the session steps a new list of machines asks for. No React and no
// `@/` import, so the tests load it without a bundler.
import type { MachineSummary } from "./connectorText.ts";

const picked = new Map<string, string>();

interface Row {
  id: string;
  connection: { machine_id?: string | null } | null;
}

/** The library's rows changed: the profiles whose machine is another one now. */
export function setConnectorMachines(rows: readonly Row[]): string[] {
  const next = new Map(rows.flatMap((r) => (r.connection?.machine_id ? [[r.id, r.connection.machine_id] as const] : [])));
  const changed = [...new Set([...picked.keys(), ...next.keys()])].filter((id) => picked.get(id) !== next.get(id));
  picked.clear();
  next.forEach((machine, id) => picked.set(id, machine));
  return changed;
}

/** The machine the profile holds, `null` for none: nothing about a machine is sent then. */
export function connectorMachine(profileId: string): string | null {
  return picked.get(profileId) ?? null;
}

/** `args` of a connector command with the machine of its profile; other commands stay as they are. */
export function withMachine(command: string, args: Record<string, unknown> | undefined): Record<string, unknown> | undefined {
  if (!command.startsWith("connector_") || typeof args?.profileId !== "string") return args;
  // A command without an address is about no connector, except those of this computer's.
  if (!("address" in args) && !command.startsWith("connector_local_")) return args;
  return { machineId: connectorMachine(args.profileId), ...args };
}

/** The session calls a list of machines asks for. */
export interface MachineSession {
  take_only_machine(id: string, machinesJson: string, nowMs: number): boolean;
  paired_again(id: string, newKey: boolean, machinesJson: string, nowMs: number): void;
}

/** What a link entry says about its connector's machines. */
export interface MachinesHeard {
  machines: MachineSummary[] | null;
  pairedAgain: { newKey: boolean; machines: string[] } | null;
}

/** Gives the session every connector's new list once; `true` when the library may have changed. */
export function takeMachines(
  session: MachineSession,
  ids: readonly string[],
  entryOf: (id: string) => MachinesHeard,
  given: Map<string, unknown>,
  nowMs: number,
): boolean {
  let changed = false;
  for (const id of ids) {
    const { machines, pairedAgain } = entryOf(id);
    if (pairedAgain !== null && given.get(`${id} paired`) !== pairedAgain) {
      given.set(`${id} paired`, pairedAgain);
      session.paired_again(id, pairedAgain.newKey, JSON.stringify(pairedAgain.machines), nowMs);
      changed = true;
    }
    if (machines !== null && given.get(id) !== machines) {
      given.set(id, machines);
      changed = session.take_only_machine(id, JSON.stringify(machines.map((m) => m.id)), nowMs) || changed;
    }
  }
  return changed;
}
