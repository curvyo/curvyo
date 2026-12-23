// The browser's stored thumbnails on Recent rows of every workspace (`specs/yccg-cloud` ux-notes
// 21.2 and 21.11 CLOUD-RECENT-THUMBS, UX review of c2/c3, S7): a row whose workspace is not open
// shows the picture of `<id>|t|<doc>` once its workspace's thumbnails are on this device. The open
// workspace's rows take the tree's pictures (`hooks/cloudRecentView.ts`).

import { useEffect, useMemo, useRef, useState } from "react";

import type { ThumbnailState } from "@/hooks/useWorkspace";
import { onThumbnailStored, storedThumbnails } from "@/platform/browserThumbnails";

interface Decoded {
  hash: string;
  url: string;
}

/** The key of a Recent row's picture. */
export function recentThumbnailKey(workspace: string, document: string): string {
  return `${workspace}|${document}`;
}

async function decoded(png: Uint8Array): Promise<string | null> {
  const url = URL.createObjectURL(new Blob([png.slice().buffer], { type: "image/png" }));
  const image = new Image();
  image.src = url;
  try {
    await image.decode();
    return url;
  } catch {
    URL.revokeObjectURL(url);
    return null;
  }
}

/** Each Recent row's stored picture by `recentThumbnailKey`; empty when `enabled` is off (the
 * desktop). `workspaces` are the rows' workspace ids. */
export function useRecentThumbnails(enabled: boolean, workspaces: readonly string[]): ReadonlyMap<string, ThumbnailState> {
  const [pictures, setPictures] = useState<ReadonlyMap<string, Decoded>>(new Map());
  const held = useRef(new Map<string, Decoded>());
  const [stored, setStored] = useState(0);
  const ids = [...new Set(workspaces)].sort().join(",");

  useEffect(() => {
    if (!enabled) {
      return undefined;
    }
    return onThumbnailStored(() => setStored((n) => n + 1));
  }, [enabled]);

  useEffect(() => {
    if (!enabled || ids === "") {
      return undefined;
    }
    let live = true;
    void (async () => {
      for (const id of ids.split(",")) {
        const all = await storedThumbnails(id).catch(() => new Map());
        for (const [document, picture] of all) {
          const key = recentThumbnailKey(id, document);
          if (!live || held.current.get(key)?.hash === picture.hash) {
            continue;
          }
          const url = await decoded(picture.png);
          if (!live || !url) {
            continue;
          }
          const before = held.current.get(key);
          held.current.set(key, { hash: picture.hash, url });
          if (before) {
            URL.revokeObjectURL(before.url);
          }
        }
      }
      if (live) {
        setPictures(new Map(held.current));
      }
    })();
    return () => {
      live = false;
    };
  }, [enabled, ids, stored]);

  useEffect(
    () => () => {
      for (const picture of held.current.values()) {
        URL.revokeObjectURL(picture.url);
      }
      held.current = new Map();
    },
    [],
  );

  return useMemo(() => {
    const out = new Map<string, ThumbnailState>();
    for (const [key, picture] of pictures) {
      out.set(key, { kind: "thumbnail", url: picture.url });
    }
    return out;
  }, [pictures]);
}
