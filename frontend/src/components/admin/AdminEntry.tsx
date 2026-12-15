// The door of the cloud admin view (`specs/yccg-cloud/ux-notes.md` 15.7): reads the fragment and
// `/api/me` before anything else renders. A page that is no admin page, or whose `/api/me` does
// not say `active` or `renew`, is the editor with no trace of the admin (the fragment removed,
// the admin chunk never requested). The tab of the view starts no editor, wasm session or sync
// connection: only the wasm module for the words.

import { type ReactNode, Suspense, lazy, useEffect, useState } from "react";

import type { AdminWho } from "@/components/admin/AdminView";
import { TooltipProvider } from "@/components/ui/tooltip";
import { type Alert, ME_PATH, ME_TIMEOUT_MS, alertOfReturn, readMe, readReturn, withoutFragment } from "@/lib/account";
import { readAdminWindow } from "@/lib/cloudAdmin";
import { readCloudName } from "@/lib/cloudAdmin";
import { ADMIN_FRAGMENT, type AdminPage, VIEW, isAdminEntry, pageAfterMe, readIntent, writeIntent } from "@/lib/cloudAdminView";
import { WELL_KNOWN_PATH } from "@/lib/cloudOrigin";
import { wasmReady } from "@/lib/editorSession";
import { getText } from "@/lib/fetchText";
import { isTauri } from "@/platform/host";

const AdminView = lazy(() => import("@/components/admin/AdminView"));

/** What the door decided. */
type Door =
  | { kind: "asking" }
  | { kind: "editor" }
  | { kind: "admin"; who: AdminWho; initial: AdminPage; cloudName: string; alert: Alert | null };

/** The decision for this page load, made once. */
function candidate(): boolean {
  if (typeof window === "undefined" || isTauri) {
    return false;
  }
  let intent = false;
  try {
    intent = readIntent(() => window.sessionStorage);
  } catch {
    intent = false;
  }
  return isAdminEntry(window.location.hash, intent);
}

export function AdminEntry({ editor }: { editor: ReactNode }) {
  const [door, setDoor] = useState<Door>(() => (candidate() ? { kind: "asking" } : { kind: "editor" }));
  useEffect(() => {
    if (door.kind !== "asking") {
      return;
    }
    let live = true;
    void (async () => {
      const hash = window.location.hash;
      const back = hash.startsWith("#signin=") ? readReturn(hash) : null;
      // No request before the wasm module is ready (the lesson of b1 and b2a); the words need it.
      await wasmReady();
      const me = await getText(ME_PATH, { credentials: "same-origin" }, ME_TIMEOUT_MS);
      const page = me.status === 200 ? pageAfterMe(readAdminWindow(me.text)) : "editor";
      const read = me.status === 200 ? readMe(me.text) : null;
      if (!live) {
        return;
      }
      writeIntent(() => window.sessionStorage, false);
      if (page === "editor" || read === null || !read.signedIn) {
        // No trace: a typed `/#admin` leaves with its fragment; the return of a sign-in is the
        // editor's own to read.
        if (hash === ADMIN_FRAGMENT) {
          window.history.replaceState(null, "", withoutFragment(window.location));
        }
        setDoor({ kind: "editor" });
        return;
      }
      // The view's own address, whatever brought the page here (the sign-in's return included).
      window.history.replaceState(null, "", `${withoutFragment(window.location)}${ADMIN_FRAGMENT}`);
      const known = await getText(WELL_KNOWN_PATH, { credentials: "omit" }, ME_TIMEOUT_MS);
      if (!live) {
        return;
      }
      setDoor({
        kind: "admin",
        who: { name: read.name, providerId: read.providerId, provider: read.provider },
        initial: page === "view" ? VIEW : { phase: "fresh", ended: false },
        cloudName: known.status === 200 ? readCloudName(known.text) : "",
        alert: back === null ? null : alertOfReturn(back),
      });
    })();
    return () => {
      live = false;
    };
  }, [door.kind]);
  if (door.kind === "editor") {
    return <>{editor}</>;
  }
  if (door.kind === "asking") {
    return null;
  }
  return (
    <TooltipProvider>
      <Suspense fallback={null}>
        <AdminView who={door.who} initial={door.initial} cloudName={door.cloudName} alert={door.alert} />
      </Suspense>
    </TooltipProvider>
  );
}
