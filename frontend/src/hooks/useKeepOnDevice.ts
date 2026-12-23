// Keep on this device in a browser's Workspace header (`specs/yccg-cloud` criterion 53, ux-notes
// 20.4): the mark in the store and the page's kept set, the open link switched to all mode and back,
// and the store's cap applied again when the mark goes. The mode rules are `lib/subsetStart.ts`'s.

import { useCallback, useState } from "react";

import { heldForKeep, heldJson, keptHere } from "@/lib/subsetStart";
import { evictWithinCap, heldStreamsOf, setKept } from "@/platform/browserStreams";
import { isTauri } from "@/platform/host";
import { type WasmSession, container_unacknowledged } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface KeepOnDeviceApi {
  /** The toggle is in the header: a browser's open workspace that syncs. */
  shown: boolean;
  pressed: boolean;
  /** Why it does nothing ("This device is open in another tab."), "" when it acts. */
  greyed: string;
  toggle: () => void;
}

export function useKeepOnDevice(deps: {
  getSession: () => WasmSession | null;
  openId: string;
  /** The open workspace syncs with its room (not "On this device only"). */
  synced: boolean;
  otherTab: string;
}): KeepOnDeviceApi {
  const { getSession, openId, synced, otherTab } = deps;
  // The kept set is the page's; a toggle re-renders.
  const [, setRevision] = useState(0);
  const pressed = openId !== "" && keptHere.has(openId);

  const toggle = useCallback(() => {
    if (otherTab !== "" || openId === "") {
      return;
    }
    const on = !keptHere.has(openId);
    keptHere.set(openId, on);
    setRevision((n) => n + 1);
    void (async () => {
      // The mark is set at once, offline too; the receiving starts when the room is reached.
      await setKept(openId, on).catch(() => undefined);
      const held = await heldStreamsOf(openId).catch(() => ({ untagged: 0, streams: [] }));
      // Pressed here the link is in subset mode: no file counts as here (must 4).
      getSession()?.workspace_keep(on, heldJson(heldForKeep(held, { alreadyKept: false })));
      if (!on) {
        // Nothing is deleted; the documents fall under the cap's rule like any opened one (53 d).
        await evictWithinCap({ workspace: openId, document: "" }, container_unacknowledged).catch(() => 0);
      }
    })();
  }, [getSession, openId, otherTab]);

  return { shown: !isTauri && openId !== "" && synced, pressed, greyed: otherTab, toggle };
}
