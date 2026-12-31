// What the maker typed into the Connector program form and nothing has taken yet (`specs/0177`
// criteria 41, 49, 50): the connector's rows once, each machine's by its id. No React and no `@/`
// import, so the tests load it without a bundler.
import { type Form, type HostSettings, formsDiffer, hostOf, issueOf } from "./connectorLaunch.ts";

export interface Seed {
  machineId: string | null;
  unbound: boolean;
  /** Changes when the form must be read again. */
  key: number;
}

/** The next seed. The one machine of a connector binding itself (none before, nothing to pick)
 * keeps the typed rows; a pick, a rebinding and a move to another machine start over. */
export function nextSeed(seed: Seed, machineId: string | null, unbound: boolean): Seed {
  if (seed.machineId === machineId && seed.unbound === unbound) return seed;
  const other = seed.machineId !== machineId && (seed.machineId !== null || seed.unbound);
  return { machineId, unbound, key: seed.key + (other ? 1 : 0) };
}

const CONNECTOR_ROWS = ["name", "listenPort", "reachable", "advertise", "logLevel"] as const;
type ConnectorRows = Pick<Form, (typeof CONNECTOR_ROWS)[number]>;
type MachineRows = Omit<Form, keyof ConnectorRows>;

/** `form` with the connector's rows of `other`. */
function withConnectorOf(form: Form, other: ConnectorRows): Form {
  const next = { ...form };
  for (const key of CONNECTOR_ROWS) (next as Record<string, unknown>)[key] = other[key];
  return next;
}

/** A form that was read for another machine than the draft was typed for: the connector's rows the
 * maker touched stay, the machine's go (UX notes M10). */
export function movedDraft(draft: Form, oldBase: Form, newBase: Form): Form {
  const kept: Record<string, unknown> = { ...newBase };
  for (const key of CONNECTOR_ROWS) if (draft[key] !== oldBase[key]) kept[key] = draft[key];
  return kept as unknown as Form;
}

/** The drafts for this computer's stopped connector; "" is the machine that has no id yet. */
export interface Drafts {
  connector: ConnectorRows | null;
  machines: Readonly<Record<string, MachineRows>>;
}

export const NO_DRAFTS: Drafts = { connector: null, machines: {} };

/** The rows as the form of `machine` shows them: the file's, and the drafts over them. `null`: the
 * profile has no machine, so no machine's draft shows. */
export function draftedForm(base: Form, drafts: Drafts, machine: string | null): Form {
  const own = machine === null ? undefined : drafts.machines[machine];
  return { ...base, ...drafts.connector, ...own };
}

function without(drafts: Drafts, machine: string): Record<string, MachineRows> {
  return Object.fromEntries(Object.entries(drafts.machines).filter(([id]) => id !== machine));
}

/** The drafts after `form` was typed: a part that equals the file's is none. */
export function withDraft(drafts: Drafts, machine: string | null, form: Form, base: Form): Drafts {
  const connector = formsDiffer(withConnectorOf(base, form), base) ? withConnectorOf(base, form) : null;
  const { name, listenPort, reachable, advertise, logLevel, ...rows } = form;
  const machines = machine === null ? { ...drafts.machines } : without(drafts, machine);
  if (machine !== null && formsDiffer(withConnectorOf(form, base), base)) machines[machine] = rows;
  return { connector: connector === null ? null : { name, listenPort, reachable, advertise, logLevel }, machines };
}

/** The drafts without a machine that was removed. */
export function withoutMachine(drafts: Drafts, machine: string): Drafts {
  return { ...drafts, machines: without(drafts, machine) };
}

/** The complete drafts of the other machines, which a Start writes too (criterion 49): those the
 * file still has and no mark fixes. */
export function startDrafts(drafts: Drafts, shown: Form, own: string | null, listed: readonly { id: string; fixed: boolean }[]): [string, HostSettings][] {
  return listed.flatMap(({ id, fixed }): [string, HostSettings][] => {
    const rows = drafts.machines[id];
    if (id === "" || id === own || fixed || rows === undefined) return [];
    const form = { ...shown, ...rows };
    const settings = issueOf(form) === null ? hostOf(form) : null;
    return settings === null ? [] : [[id, settings]];
  });
}

/** What is left after a Start: the incomplete drafts of other machines. */
export function afterStart(drafts: Drafts, own: string | null, written: readonly string[]): Drafts {
  const left = Object.entries(drafts.machines).filter(([id]) => id !== (own ?? "") && !written.includes(id));
  return { connector: null, machines: Object.fromEntries(left) };
}
