// The Connector pick's rows of one enrolled connector (`specs/0177` ux-notes 5.3, criterion 44):
// one per machine when it has several, the connector alone otherwise. No React and no `@/` import,
// so the tests load it without a bundler.
import type { MachineSummary } from "./connectorText.ts";

export interface CloudRow {
  /** The room, and behind a space the machine for a row of one of several. */
  id: string;
  /** "Laser PC · Router", or "Laser PC". */
  name: string;
  room: string;
  machine: MachineSummary | null;
}

export function cloudRows(rows: readonly { room: string; label: string; machines: MachineSummary[] | null }[]): CloudRow[] {
  return rows.flatMap(({ room, label, machines }): CloudRow[] =>
    machines !== null && machines.length > 1
      ? machines.map((machine) => ({ id: `${room} ${machine.id}`, name: `${label} · ${machine.name}`, room, machine }))
      : [{ id: room, name: label, room, machine: null }],
  );
}

/** The room and machine id a picked row means; no machine for a row of a whole connector. */
export function pickedRow(id: string): { room: string; machine: string | null } {
  const [room = "", machine] = id.split(" ");
  return { room, machine: machine ?? null };
}
