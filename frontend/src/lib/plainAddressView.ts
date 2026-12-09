// A stored plain address in the Share view (`specs/yccg-cloud/ux-notes.md` 3.2): a workspace whose
// link names an address the transport rule refuses is never dialled, so its state is not
// "offline" (a network state) but "Address must change" (S1), on the File tab's header line, the
// pill and the tab's state line. The people stay as last known, all offline.

import type { ShareView } from "@/hooks/useCollaboration";

/** The state name of a workspace on a plain address (the pill shows `CloudOff` for it). */
export const ADDRESS_STATE = "address";

/**
 * `view` as the tab, the header line and the pill show it. `refusal` is the rule's text for an
 * address (empty when it may be dialled), `short` the state word S1.
 */
export function plainAddressView(view: ShareView, refusal: (address: string) => string, short: string): ShareView {
  const workspace = view.workspace;
  if (!workspace || workspace.joining || !view.live || !view.server || refusal(view.server) === "") {
    return view;
  }
  return {
    ...view,
    state: ADDRESS_STATE,
    stateLine: short,
    pillText: short,
    pillName: `Collaboration, workspace ${workspace.name}, ${short.toLowerCase()}`,
    online: false,
    participants: view.participants.map((p) => ({ ...p, online: false })),
    workspace: { ...workspace, headerLine: short, receiving: null },
  };
}
