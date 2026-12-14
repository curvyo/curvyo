// The Machine pane's open state for the canvas area (`specs/3q0n-machine-setup-and-jog` UX notes
// 0.1, 0.2, 0.5): which profile it shows and the tab, remembered on this computer. The pane's
// Settings model lives in the editor session; this only says whether and for whom it is open.

/** The tabs built so far; Jog arrives with slice 4. */
export type MachineTab = "setup" | "settings";

/** The key of the remembered tab in this computer's storage. */
export const MACHINE_PANE_KEY = "curvyo.machine-pane";
/** The pane's DOM id, named by every toggle's `aria-controls`. */
export const MACHINE_PANE_ID = "machine-pane";

/** The id of a machine row's toggle, where the focus returns when the pane closes inside. */
export const machineToggleId = (id: string) => `machine-pane-toggle-${id}`;

/** The pane's and the drawing's minimum widths beside each other, px (UX 0.2). */
export const MACHINE_PANE_MINIMUMS = { pane: 360, drawing: 360 };

interface State {
  /** The profile the pane shows, `null` while it is closed. */
  profileId: string | null;
  /** The pane was opened by a key: its first control takes the focus. */
  byKey: boolean;
}

let state: State = { profileId: null, byKey: false };
const listeners = new Set<() => void>();

function changed(): void {
  for (const listener of listeners) listener();
}

export function subscribeMachinePane(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function machinePaneState(): State {
  return state;
}

/** Opens the pane for `profileId`, or switches it to that profile. */
export function openMachinePane(profileId: string, byKey: boolean): void {
  state = { profileId, byKey };
  changed();
}

export function closeMachinePane(): void {
  if (state.profileId === null) return;
  state = { profileId: null, byKey: false };
  changed();
}

/** The toggle of `profileId` pressed: opens it, or closes it when it is open for that profile. */
export function toggleMachinePane(profileId: string, byKey: boolean): void {
  if (state.profileId === profileId) closeMachinePane();
  else openMachinePane(profileId, byKey);
}

/** The pane's tab on this computer; `null` when nothing usable is stored (UX 0.5 then decides). */
export function rememberedTab(storage: Pick<Storage, "getItem"> | null = safeStorage()): MachineTab | null {
  try {
    const parsed: unknown = JSON.parse(storage?.getItem(MACHINE_PANE_KEY) ?? "null");
    const tab = (parsed as { tab?: unknown } | null)?.tab;
    return tab === "settings" || tab === "setup" ? tab : null;
  } catch {
    return null;
  }
}

/** Remembers `tab`; a storage that refuses is not an error (the pane works without it). */
export function rememberTab(tab: MachineTab, storage: Pick<Storage, "setItem"> | null = safeStorage()): void {
  try {
    storage?.setItem(MACHINE_PANE_KEY, JSON.stringify({ tab }));
  } catch {
    // Private window or blocked storage: the tab is not remembered.
  }
}

function safeStorage(): Storage | null {
  try {
    return typeof window === "undefined" ? null : window.localStorage;
  } catch {
    return null;
  }
}
