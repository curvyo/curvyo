// The CNC 3D preview pane's state for the Operations tab (`specs/aavx-cnc-3d-preview-panel`
// criteria 1, 9): whether its toggle shows and is pressed, and the way to press it and to hand the
// session the selected operation rows. The session holds the pane's state; `useCncPanel`
// publishes it here once per change.

/** What the Operations tab's toggle shows. */
export interface CncPanelToggleState {
  /** The active page has a CNC operation: the toggle is in the tree. */
  available: boolean;
  /** The pane is open. */
  open: boolean;
  /** The canvas can draw WebGL 2; without it the toggle is greyed in place. */
  webgl: boolean;
  /** A map or mesh builds: the toggle turns its busy look after 150 ms (UX §2). */
  building: boolean;
}

let state: CncPanelToggleState = { available: false, open: false, webgl: true, building: false };
const listeners = new Set<() => void>();
let handlers: { toggle: (byKey: boolean) => void; highlight: (keys: string[]) => void } | null = null;

export function subscribeCncPanel(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function cncPanelState(): CncPanelToggleState {
  return state;
}

/** The hook's publication of the session's state. */
export function publishCncPanel(next: CncPanelToggleState): void {
  if (
    next.available === state.available &&
    next.open === state.open &&
    next.webgl === state.webgl &&
    next.building === state.building
  )
    return;
  state = next;
  for (const listener of listeners) listener();
}

/** The hook's handlers for the toggle and the highlight. */
export function registerCncPanelHandlers(next: typeof handlers): () => void {
  handlers = next;
  return () => {
    if (handlers === next) handlers = null;
  };
}

/** The toggle pressed; `byKey` when Enter or Space pressed it (the focus then goes to the
 * surface, UX §5). */
export function toggleCncPanel(byKey: boolean): void {
  handlers?.toggle(byKey);
}

/** The Operations tab's selected rows, as their operation ids' text (criterion 9). */
export function setCncPanelHighlight(keys: string[]): void {
  handlers?.highlight(keys);
}

/** The toggle's DOM id: `aria-controls` of the toggle names the pane, and the focus returns
 * here when the pane closes with the focus inside it (UX §5). */
export const CNC_PANEL_TOGGLE_ID = "cnc-3d-preview-toggle";
/** The pane's DOM id. */
export const CNC_PANEL_ID = "cnc-3d-preview";
