// The shapes `curvyo-connector-core::machine_list_view` hands the page as JSON (`specs/0177`).
export interface PillView {
  text: string;
  failure: boolean;
  full?: string;
}

export interface MachineRowView {
  id: string;
  name: string;
  line: string;
  fixed: boolean;
  pill?: PillView;
  label: string;
}

export interface PickView {
  shown: boolean;
  label: string;
  removed: boolean;
  unbound: boolean;
  named?: string;
  rows: { id: string; name: string; detail: string; status?: string; selected: boolean }[];
}

/** The `data-pick-list` name of a profile's Machine pick: each open machine body has its own. */
export const machinePickName = (profileId: string): string => `connector-machine-pick-${profileId}`;
