// The browser's thumbnails on the open cloud workspace's document rows (`specs/yccg-cloud` c2
// stage 4, criteria 46 and 65, ux-notes 20.5): the stored pictures of `<id>|t|<doc>` decoded into
// object URLs, and per row the one the session says it shows (`workspace_thumbnails_json`). A
// newer picture replaces the old one only once it is decoded, so a row never flashes to the
// placeholder; the slot's size is fixed, so no row moves. Asking for the pictures and storing them
// is `lib/linkSyncState.ts`'s.

import { useEffect, useMemo, useRef, useState } from "react";

import type { ThumbnailState } from "@/hooks/useWorkspace";
import { type ShownThumbnail, shownByPath } from "@/lib/cloudThumbnails";
import { pathKey, type WorkspaceRowData } from "@/lib/workspaceRows";
import { onThumbnailStored, storedThumbnails } from "@/platform/browserThumbnails";
import type { WasmSession } from "@/wasm-bindings/curvyo_editor_wasm.js";

interface Decoded {
  hash: string;
  url: string;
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

/** Each document row's cloud thumbnail by `pathKey`; empty when `enabled` is off (the desktop
 * shows its files' own). */
export function useCloudThumbnails(deps: {
  enabled: boolean;
  getSession: () => WasmSession | null;
  workspace: string;
  rows: readonly WorkspaceRowData[];
}): ReadonlyMap<string, ThumbnailState> {
  const { enabled, getSession, workspace, rows } = deps;
  const [pictures, setPictures] = useState<ReadonlyMap<string, Decoded>>(new Map());
  const held = useRef(new Map<string, Decoded>());
  const [stored, setStored] = useState(0);

  useEffect(() => {
    if (!enabled) {
      return undefined;
    }
    return onThumbnailStored((id) => {
      if (id === workspace) {
        setStored((n) => n + 1);
      }
    });
  }, [enabled, workspace]);

  useEffect(() => {
    if (!enabled || workspace === "") {
      return undefined;
    }
    let live = true;
    void storedThumbnails(workspace)
      .then(async (all) => {
        for (const [document, picture] of all) {
          if (!live || held.current.get(document)?.hash === picture.hash) {
            continue;
          }
          const url = await decoded(picture.png);
          if (!live || !url) {
            continue;
          }
          const before = held.current.get(document);
          held.current.set(document, { hash: picture.hash, url });
          if (before) {
            URL.revokeObjectURL(before.url);
          }
        }
        if (live) {
          setPictures(new Map(held.current));
        }
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [enabled, workspace, stored]);

  // Another workspace's pictures go with it.
  useEffect(
    () => () => {
      for (const picture of held.current.values()) {
        URL.revokeObjectURL(picture.url);
      }
      held.current = new Map();
    },
    [workspace],
  );

  return useMemo(() => {
    if (!enabled) {
      return new Map();
    }
    let shown: ShownThumbnail[] = [];
    try {
      shown = JSON.parse(getSession()?.workspace_thumbnails_json() ?? "[]") as ShownThumbnail[];
    } catch {
      shown = [];
    }
    // Read again with every list change the rows show (`rows`) and every arrival (`pictures`).
    return rows.length > 0 ? shownByPath(shown, pictures, pathKey) : new Map();
  }, [enabled, getSession, pictures, rows]);
}
