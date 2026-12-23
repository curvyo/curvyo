// The File tab's cloud sections (`specs/yccg-cloud` c1, `ux-notes.md` 18): assembles the rows and
// the greyed states from the group's replicas with the rules of `lib/cloudList.ts`. Rows come
// from the devices list and what this device holds, never from a scan of the browser's store;
// every word is `cloud_list_text`'s.

import { useEffect, useMemo, useState } from "react";

import type { CollaborationApi } from "@/hooks/useCollaboration";
import type { DevicesApi } from "@/hooks/useDevices";
import type { WorkspaceApi } from "@/hooks/useWorkspace";
import {
  type CloudRow,
  type PickRow,
  type Section,
  type StoredWorkspace,
  buildRows,
  defaultPick,
  fullLines,
  heldIds,
  inDeviceGroup,
  lockedRowReason,
  newWorkspaceReason,
  pickRows,
  saveToCloud,
  sections as sectionsFor,
  unlisted,
} from "@/lib/cloudList";
import { copyMarks } from "@/lib/cloudRowHere";
import { type RecentRow, parseRecentRows } from "@/lib/cloudRecent";
import { backgroundWorkspaces } from "@/lib/backgroundWorkspace";
import { noGroupReason } from "@/lib/startHere";
import type { ListFetchApi } from "@/hooks/useListFetch";
import { copiesOf } from "@/platform/browserStreams";
import { wasmLoaded } from "@/lib/wasmState";
import { invoke, isTauri } from "@/platform/host";
import {
  type WasmSession,
  cloud_list_marker_server,
  cloud_list_row,
  cloud_list_section_name,
  cloud_list_text,
  cloud_not_here_reason,
  cloud_open_word,
  devices_browser_text,
  devices_text,
  server_shown,
  workspace_tree_words_json,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** One workspace row with its words (`cloud_list_row`). */
export interface RowView extends CloudRow {
  count: string;
  line: string;
  tooltip: string;
  label: string;
  /** Why a press does nothing, shown as the tooltip; "" when it opens. */
  greyed: string;
  /** Browser: its list is being fetched (`aria-busy`, line 2 "Receiving..."). */
  busy: boolean;
  /** Browser: its list is in this browser's storage (a press opens it at once). */
  listHere: boolean;
}

export interface CloudSectionView {
  server: string;
  shown: string;
  name: string;
  /** The worst state of the group room on this cloud, empty when all is well. */
  stateLine: string;
  /** Lines of 7.2 for the open workspace's room: the 90 percent line and the full alert. */
  fullLines: { text: string; alert: boolean }[];
  rows: RowView[];
  /** Browser only: the heading button's reason when greyed ("" when it may run). */
  newReason: string;
  /** Save to cloud...: shown, and its reason when greyed. */
  save: { shown: boolean; reason: string };
  pick: PickRow[];
  pickDefault: string | null;
  /** The cloud's Recent of this section (`specs/yccg-cloud` c3, ux-notes 21.1); empty hides it. */
  recent: RecentRow[];
}

export interface CloudListApi {
  sections: CloudSectionView[];
  /** The names of the workspaces of this cloud, for "exists" and the free name. */
  taken: (server: string) => string[];
  /** "Offline" while the device group's cloud is unreachable, else "" (the open workspace's
   * header says it too, c1 UX pass 5). */
  offline: string;
}

export interface CloudListDeps {
  devices: DevicesApi;
  workspace: WorkspaceApi;
  collab: CollaborationApi;
  /** The open project is a document of a workspace. */
  projectInWorkspace: boolean;
  signedIn: boolean;
  /** "Press Start in this browser ..." or "Press Restore my devices ..." while the Account block
   * shows that control, else `""`. */
  startFirst: string;
  /** Browser: the list fetch of a pressed workspace row (`specs/yccg-cloud` 20.2). */
  listFetch?: ListFetchApi;
  /** The open document's session: its held list names Recent's rows (c3, ux-notes 21.1). */
  openSession?: () => WasmSession | null;
}

/** The workspace lists this page holds, as `recent_rows_json` reads them: the open session's and
 * every live background workspace's (a held list's name wins, and a document it lacks is not
 * shown, ux-notes 21.1). */
function heldPaths(open: WasmSession | null): string {
  const lists = new Map<string, string>();
  const sessions = [open, ...[...backgroundWorkspaces().values()].filter((r) => r.live).map((r) => r.session)];
  for (const session of sessions) {
    const json = session?.workspace_recent_paths_json() ?? "";
    if (json === "") {
      continue;
    }
    const workspace = (JSON.parse(json) as { workspace: string }).workspace;
    if (!lists.has(workspace)) {
      lists.set(workspace, json);
    }
  }
  return `[${[...lists.values()].join(",")}]`;
}

type Copies = ReadonlyMap<string, { listHere: boolean; kept: boolean; documentsHere: number }>;

/** What this browser holds of each listed workspace, read again every few seconds and when the
 * list or the open workspace changes (`specs/yccg-cloud` 20.3, 20.4). */
function useCopies(listedKey: string, openName: string): Copies {
  const [copies, setCopies] = useState<Copies>(new Map());
  useEffect(() => {
    if (isTauri) {
      return undefined;
    }
    let cancelled = false;
    const read = () =>
      void copiesOf(listedKey.split(",").filter((id) => id !== ""))
        .then((next) => {
          if (!cancelled) {
            setCopies(next);
          }
        })
        .catch(() => undefined);
    read();
    const timer = window.setInterval(read, 3_000);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
    };
  }, [listedKey, openName]);
  return copies;
}

/** Whether a cloud is configured at all: a group, or a Server of the page (criterion 62); on the
 * desktop one section per cloud a row lives on (`rowServers`, criterion 66). */
export function cloudSections(deps: CloudListDeps, rowServers: readonly string[] = [deps.devices.cloud.server]): Section[] {
  return sectionsFor({
    desktop: isTauri,
    groupServer: deps.devices.cloud.server,
    originServer: deps.collab.server,
    rowServers,
    shown: server_shown,
  });
}

/** The cloud of each workspace the desktop holds, from its marker's `share.json` (criterion 66):
 * a workspace joined on a friend's cloud is a row of that cloud's section. Read again when the
 * held set changes. */
function useHeldServers(held: ReadonlySet<string>, loaded: boolean): ReadonlyMap<string, string> {
  const [servers, setServers] = useState<ReadonlyMap<string, string>>(new Map());
  const key = [...held].sort().join(",");
  useEffect(() => {
    if (!isTauri || !loaded) {
      return;
    }
    let cancelled = false;
    void (async () => {
      const next = new Map<string, string>();
      for (const id of key.split(",").filter((k) => k !== "")) {
        const marker = await invoke<{ share_json: number[] } | null>("workspace_marker_share", { workspace: id }).catch(() => null);
        const server = marker ? cloud_list_marker_server(Uint8Array.from(marker.share_json)) : "";
        if (server !== "") {
          next.set(id, server);
        }
      }
      if (!cancelled) {
        setServers(next);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [key, loaded]);
  return servers;
}

/** The workspaces the browser's store holds, as its own records list them, and those of them the
 * group's list does not name whose share ended (read from the marker): the browser's "held" and
 * "On this device only", from the store and never from the page's recent list. Read again when the
 * group's list or the open workspace changes. */
function useStoredWorkspaces(listedKey: string, openName: string): { stored: StoredWorkspace[]; ended: ReadonlyMap<string, string> } {
  const [stored, setStored] = useState<StoredWorkspace[]>([]);
  const [ended, setEnded] = useState<ReadonlyMap<string, string>>(new Map());
  useEffect(() => {
    if (isTauri) {
      return;
    }
    let cancelled = false;
    void (async () => {
      const rows = await invoke<StoredWorkspace[]>("recent_workspaces").catch((): StoredWorkspace[] => []);
      const next = new Map<string, string>();
      for (const row of unlisted(rows, new Set(listedKey.split(",")))) {
        const record = await invoke<unknown>("workspace_marker_ended", { workspace: row.path }).catch(() => null);
        if (record) {
          next.set(row.path, row.name);
        }
      }
      if (!cancelled) {
        setStored(rows);
        setEnded(next);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [listedKey, openName]);
  return { stored, ended };
}

/** The receiving word of 0095's tree, read on first use (the module loads after this file). */
let receivingWord = "";

/** A browser row's marks about this device's copy (`lib/cloudRowHere.ts`). */
function browserMarks(row: CloudRow, copy: { listHere: boolean; kept: boolean; documentsHere: number } | undefined, stateWord: string, listFetch: ListFetchApi | undefined) {
  if (row.place === "device-only") {
    return null;
  }
  receivingWord ||= (JSON.parse(workspace_tree_words_json()) as { receiving: string }).receiving;
  const documents = row.summaryJson === "" ? null : ((JSON.parse(row.summaryJson) as { documents?: number | null }).documents ?? null);
  return copyMarks(
    {
      listHere: copy?.listHere ?? false,
      documentsHere: copy?.documentsHere ?? 0,
      documents,
      kept: copy?.kept ?? false,
      receiving: listFetch?.receiving(row.id) ?? false,
      reachable: stateWord === "",
    },
    {
      receiving: receivingWord,
      notAvailableOffline: cloud_open_word("not-available-offline"),
      notHereReason: cloud_not_here_reason(row.name),
    },
  );
}

export function useCloudList(deps: CloudListDeps): CloudListApi {
  const { devices, workspace, collab } = deps;
  const view = devices.view;
  // Every word is the module's: until it is loaded (the Properties panel's first render) there
  // are no words and so no section (finding 1 of UX pass 1).
  const loaded = wasmLoaded();
  const listedIds = view ? view.workspaces.filter((w) => w.on && !w.left).map((w) => w.id).join(",") : "";
  const { stored, ended } = useStoredWorkspaces(listedIds, workspace.name);
  const copies = useCopies(listedIds, workspace.name);

  // The browser selects the workspace the switch opened, the one the section's header names
  // (`lib/workspaceSwitch.ts`, c1 UX pass 4 N18); the desktop the one its link names.
  const openId = isTauri
    ? collab.view.workspace && !collab.view.workspace.joining
      ? collab.view.workspace.id
      : ""
    : workspace.openId;
  const held = isTauri ? devices.cloud.held() : heldIds(stored);
  const servers = useHeldServers(isTauri ? held : new Set(), loaded);
  const states = useMemo(() => new Map(Object.entries(view?.rowStates ?? {})), [view?.rowStates]);
  // The times on the rows read against the moment the list was first drawn; a day later the next
  // change of the list reads again.
  const [now] = useState(() => Date.now());
  const [offset] = useState(() => -new Date().getTimezoneOffset());
  const group = devices.cloud.server;
  if (!loaded) {
    return { sections: [], taken: () => [], offline: "" };
  }
  const rowInput = {
    workspaces: view?.workspaces ?? [],
    held,
    ended,
    openId,
    states,
    sharedWith: new Map<string, number>(),
    desktop: isTauri,
    notOnThisComputer: cloud_list_text("not-on-this-computer"),
    servers,
    groupServer: group,
  };
  const allRows = buildRows(rowInput);
  const list = cloudSections(deps, isTauri ? [group, ...allRows.map((row) => row.server)] : [group]);
  const block = devices.cloud.newWorkspaceBlock(devices.tabReason !== "", deps.signedIn);
  const otherTab = devices.tabReason !== "";
  const otherTabText = otherTab ? devices_browser_text("other-tab") : "";

  // Recent is the group's (criterion 49): none in no group, while off, or on a removed device.
  const groupNow = devices.cloud.group();
  const keepsRecent = groupNow !== null && view !== null && view !== undefined && !view.removed && view.keepRecent !== false;
  const heldLists = keepsRecent ? heldPaths(deps.openSession?.() ?? null) : "[]";

  const sectionViews = list.map((section): CloudSectionView => {
    const rows = allRows
      .filter((row) => row.server === section.server)
      .map((row): RowView => {
        const marks = isTauri ? null : browserMarks(row, copies.get(row.id), view?.stateWord ?? "", deps.listFetch);
        const words = JSON.parse(cloud_list_row(row.name, row.summaryJson, row.place, row.sharedWith, marks?.here ?? "", now, offset)) as {
          count: string;
          line: string;
          tooltip: string;
          name: string;
        };
        // A tab without the device lock opens no group workspace (c1 review R3).
        const locked = otherTab ? lockedRowReason(row, otherTabText) : "";
        const grey = locked !== "" ? locked : (marks?.greyed ?? "");
        return {
          ...row,
          openable: row.openable && grey === "",
          greyed: grey,
          count: words.count,
          line: marks?.line || words.line,
          tooltip: grey === "" ? words.tooltip : grey,
          label: words.name,
          busy: marks?.busy ?? false,
          listHere: copies.get(row.id)?.listHere ?? false,
        };
      });
    const pick: PickRow[] = pickRows(
      rows,
      cloud_list_text("on-this-device-only"),
      (row) => (row.summaryJson === "" ? null : ((JSON.parse(row.summaryJson) as { modified: number | null }).modified ?? null)),
      (row) => (row as RowView).line,
    );
    // A tab without the device lock draws the saved group (R3): in it, greyed.
    const inGroup = inDeviceGroup({ groupServer: group, live: devices.cloud.group() !== null, otherTab, drawn: view !== null });
    const full = section.server === group ? fullLines(rows, view?.storage) : [];
    return {
      server: section.server,
      shown: section.shown,
      name: cloud_list_section_name(section.shown),
      stateLine: section.server === group ? (view?.stateWord ?? "") : "",
      fullLines: full,
      rows,
      newReason: isTauri
        ? ""
        : newWorkspaceReason({
            inGroup,
            cannotStart: noGroupReason(deps.startFirst !== "", deps.startFirst, devices_browser_text("cannot-start")),
            block,
            otherTab,
            otherTabText: devices_browser_text("other-tab"),
          }),
      save: saveToCloud({
        projectOutsideWorkspace: !deps.projectInWorkspace,
        inGroup,
        block,
        notConnectedText: devices_text("not-connected"),
        pickable: pick.filter((p) => p.reason === "").length,
        browser: !isTauri,
        noWorkspaceYet: cloud_list_text("no-workspace-yet"),
        otherTab,
        otherTabText: devices_browser_text("other-tab"),
      }),
      pick,
      pickDefault: defaultPick(pick),
      recent:
        keepsRecent && groupNow
          ? parseRecentRows(
              groupNow.recent_rows_json(
                JSON.stringify(rows.filter((row) => row.place !== "device-only").map((row) => ({ id: row.id, name: row.name }))),
                heldLists,
                Date.now(),
                offset,
              ),
            )
          : [],
    };
  });

  const offlineWord = cloud_list_text("offline");
  return {
    sections: sectionViews,
    taken: (server) => sectionViews.find((s) => s.server === server)?.rows.map((r) => r.name) ?? [],
    offline: view?.stateWord === offlineWord ? offlineWord : "",
  };
}
