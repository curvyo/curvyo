// The font rows' sync for the page (`specs/0116-library-sync` slice 2): the engine of
// `lib/fontSync.ts` held for the life of the device group hook, the toggle the Curvyo family rows
// read, and the slow poll's pump. Everything it decides is Rust's (the group, the budgets, the
// words); this hook only moves what the host holds.
import { useCallback, useEffect, useRef } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import type { FontSyncApi } from "@/lib/devicesApi";
import { rememberInstalledCatalogueFonts, setCatalogueRegistrar } from "@/lib/catalogueFonts";
import { FontSync } from "@/lib/fontSync";
import { type InstalledCatalogueFont, getInstalledCatalogueFonts } from "@/lib/onlineApi";
import { type LibrarySyncView } from "@/lib/librarySyncView";
import type { WasmDeviceGroup } from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface FontSyncHook {
  api: FontSyncApi;
  /** The slow poll: one pump of the engine for `group`. */
  pump: (group: WasmDeviceGroup, newItems: boolean) => void;
  /** The maker deleted a Curvyo font: these host ids lose their entries. */
  forget: (ids: string[]) => void;
}

/** `view` is the group's library view (`null` without a group); `reread` reads it again. */
export function useFontSync(
  editor: EditorSession,
  view: LibrarySyncView | null,
  groupRef: { current: WasmDeviceGroup | null },
  showNotice: (text: string, ms: number, anchor: "canvas", role: "status") => void,
  reread: () => void,
): FontSyncHook {
  const latest = useRef({ editor, view, showNotice, reread });
  useEffect(() => {
    latest.current = { editor, view, showNotice, reread };
  });
  const engine = useRef<FontSync | null>(null);
  engine.current ??= new FontSync({
    refreshFonts: () => latest.current.editor.text.listHostFonts(),
    notice: (text) => latest.current.showNotice(text, 5000, "canvas", "status"),
    changed: () => latest.current.reread(),
  });
  const published = useRef<InstalledCatalogueFont[]>([]);
  // The installed catalogue fonts the group's list holds: the host's rows and the sessions' sewing
  // read them (`specs/0160-embroidery` EM66, EM67).
  const publishCatalogue = useCallback((group: WasmDeviceGroup) => {
    const fonts = JSON.parse(group.library_font_catalogue()) as InstalledCatalogueFont[];
    const same = JSON.stringify(fonts) === JSON.stringify(published.current);
    if (!same) {
      published.current = fonts;
      void rememberInstalledCatalogueFonts(fonts);
    }
  }, []);
  // A device group now exists: what the host record holds and the list lacks is mirrored into it.
  const mirrored = useRef(false);
  const mirrorHostRecord = useCallback(async (group: WasmDeviceGroup) => {
    if (mirrored.current) {
      return;
    }
    mirrored.current = true;
    const inList = new Set((JSON.parse(group.library_font_catalogue()) as InstalledCatalogueFont[]).map((f) => f.origin));
    for (const font of await getInstalledCatalogueFonts().catch(() => [])) {
      if (font.ttf_file !== "" && !inList.has(font.origin)) {
        await engine.current?.installCatalogue(group, font);
      }
    }
    publishCatalogue(group);
  }, [publishCatalogue]);
  useEffect(() => {
    setCatalogueRegistrar(async (answer) => {
      const group = groupRef.current;
      if (!group) {
        return null;
      }
      const notice = (await engine.current?.installCatalogue(group, answer)) ?? null;
      publishCatalogue(group);
      return notice;
    });
    return () => setCatalogueRegistrar(null);
  }, [groupRef, publishCatalogue]);
  const toggle = useCallback((family: Parameters<FontSyncApi["toggle"]>[0]) => {
    const group = groupRef.current;
    const current = latest.current.view;
    if (group && current) {
      void engine.current?.toggle(group, family, current.fonts).then(latest.current.reread);
    }
  }, [groupRef]);
  const pump = useCallback(
    (group: WasmDeviceGroup, newItems: boolean) => {
      const current = latest.current.view;
      if (current) {
        void engine.current
          ?.pump(group, newItems, current.fonts)
          .then(() => mirrorHostRecord(group))
          .then(() => publishCatalogue(group))
          .catch(() => undefined);
      }
    },
    [publishCatalogue, mirrorHostRecord],
  );
  const forget = useCallback((ids: string[]) => engine.current?.forgetFiles(ids), []);
  return {
    api: {
      on: (family) => (view === null ? true : (engine.current?.isOn(family, view.fonts) ?? false)),
      toggle,
      forget,
    },
    pump,
    forget,
  };
}
