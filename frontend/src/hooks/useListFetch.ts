// A press on a workspace row whose list is not in this browser (`specs/yccg-cloud` ux-notes 20.2):
// the workspace's record is made in the store, its list is fetched by a subset join in the
// background, and the workspace opens once its marker is written; the rules are
// `lib/listFetch.ts`'s.

import { useCallback, useEffect, useRef, useState } from "react";

import { arriveForList, backgroundWorkspaces, listFetches } from "@/lib/backgroundWorkspace";
import { ListFetch, type ListFailure } from "@/lib/listFetch";
import { invoke } from "@/platform/host";
import { cloud_not_opened, normalize_server_address } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** How often a running fetch is looked at (ms). */
const LOOK_MS = 100;
/** The fetch's link stays this long after the opening so the editor claims it (ms). */
const CLAIM_MS = 10_000;

export interface ListFetchDeps {
  /** The device group's server, "" without one. */
  server: () => string;
  label: () => string;
  /** The device group's connection is up. */
  online: () => boolean;
  /** The workspace is recorded as held by this browser (My devices' folders). */
  adopted: (id: string) => void;
  /** Opens the workspace whose list arrived, with the document at `path` when the press named
   * one (a Recent press). */
  open: (id: string, path?: readonly string[]) => void;
}

export interface ListFetchApi {
  /** Fetches `id`'s list, then opens it (with the document at `path`, a Recent press). */
  fetch: (id: string, name: string, path?: readonly string[]) => void;
  /** Whether `id`'s row reads "Receiving..." now. */
  receiving: (id: string) => boolean;
  /** The line under the workspace list, "" when none. */
  failure: string;
}

async function markerHere(id: string): Promise<boolean> {
  return (await invoke<unknown>("workspace_marker_share", { workspace: id }).catch(() => null)) !== null;
}

export function useListFetch(deps: ListFetchDeps): ListFetchApi {
  const depsRef = useRef(deps);
  useEffect(() => {
    depsRef.current = deps;
  });
  const fetchRef = useRef(new ListFetch());
  const [failed, setFailed] = useState<{ name: string; why: ListFailure } | null>(null);
  const [, setSeen] = useState(0);
  const changed = useCallback(() => {
    setSeen((n) => n + 1);
    setFailed(fetchRef.current.failure);
  }, []);

  const fetch = useCallback(
    (id: string, name: string, path?: readonly string[]) => {
      const running = fetchRef.current;
      const before = running.press(id, name, Date.now());
      if (before !== "") {
        listFetches.delete(before);
      }
      changed();
      if (before === "" && listFetches.has(id)) {
        return;
      }
      listFetches.add(id);
      void (async () => {
        const { server, label, adopted } = depsRef.current;
        await invoke("create_synced_workspace", { id, synced: "", name }).catch(() => undefined);
        adopted(id);
        const runner = backgroundWorkspaces().get(id) ?? (await arriveForList(id, name, normalize_server_address(server()), label()));
        const timer = window.setInterval(() => {
          if (running.id !== id) {
            window.clearInterval(timer);
            return;
          }
          void markerHere(id).then((here) => {
            if (running.id !== id) {
              return;
            }
            const ended = runner === null || runner.connection.ended !== "";
            const outcome = running.look(Date.now(), { here, refused: ended, offline: !depsRef.current.online() });
            if (outcome === "wait") {
              changed();
              return;
            }
            window.clearInterval(timer);
            window.setTimeout(() => listFetches.delete(id), outcome === "opened" ? CLAIM_MS : 0);
            changed();
            if (outcome === "opened") {
              depsRef.current.open(id, path);
            }
          });
        }, LOOK_MS);
      })();
    },
    [changed],
  );

  const receiving = useCallback((id: string) => fetchRef.current.receiving(id, Date.now()), []);
  const failure = failed ? cloud_not_opened(failed.name, failed.why) : "";
  return { fetch, receiving, failure };
}
