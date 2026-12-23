// The page's one keeper of workspace links' local sync state (`lib/linkSyncState.ts`), on this
// build's host: the marker's `room-tagged` file or the store's `<id>|tagged` key, and in the
// browser the stored cursors of `platform/browserStreams.ts` and the thumbnails of
// `platform/browserThumbnails.ts`.

import { LinkSyncState } from "@/lib/linkSyncState";
import { parseStoredStreams, writeStoredStreams } from "@/platform/browserStreams";
import { heldThumbnails, storeThumbnail } from "@/platform/browserThumbnails";
import { invoke, isTauri } from "@/platform/host";

export const linkSync = new LinkSyncState({
  tagged: (workspace) => invoke<boolean>("workspace_room_tagged", { workspace }).then((answer) => answer === true),
  markTagged: (workspace) => invoke("mark_workspace_room_tagged", { workspace }).then(() => undefined),
  streams: isTauri
    ? null
    : async (workspace, json) => {
        const stored = parseStoredStreams(json);
        if (stored) {
          await writeStoredStreams(workspace, stored);
        }
      },
  thumbnails: isTauri ? null : { held: heldThumbnails, store: storeThumbnail },
});
