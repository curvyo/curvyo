// A cloud section's Recent on the page (`specs/yccg-cloud` c3, ux-notes 21.2, 21.3, 21.5): each
// row's state, thumbnail and words, and what a press, Remove, Clear list and Cancel do. The rows
// come from the group's devices list (`useCloudList`); the rules are `lib/cloudRecent.ts`'s.

import type { RecentRowView } from "@/components/panel/CloudRecent";
import type { CloudOpenApi } from "@/hooks/useCloudOpen";
import type { CloudSectionView } from "@/hooks/useCloudList";
import type { ListFetchApi } from "@/hooks/useListFetch";
import { recentThumbnailKey } from "@/hooks/useRecentThumbnails";
import type { ThumbnailState, WorkspaceApi } from "@/hooks/useWorkspace";
import type { CloudGroupApi } from "@/lib/devicesApi";
import { awayRows } from "@/lib/awayRows";
import { recentPress, recentRowState } from "@/lib/cloudRecent";
import { pathKey, samePath, thumbnailKey } from "@/lib/workspaceRows";
import { documentsHere } from "@/platform/browserStreams";
import { isTauri } from "@/platform/host";
import {
  cloud_list_text,
  cloud_not_here_reason,
  cloud_open_word,
  cloud_recent_row_name,
  workspace_tree_words_json,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export interface CloudRecentDeps {
  cloud: CloudGroupApi;
  workspace: WorkspaceApi;
  cloudOpen: CloudOpenApi;
  listFetch: ListFetchApi;
  /** Browser: the open workspace's cloud thumbnails by row path. */
  cloudThumbnails: ReadonlyMap<string, ThumbnailState>;
  /** Browser: every workspace's stored pictures by `recentThumbnailKey` (S7). */
  recentThumbnails: ReadonlyMap<string, ThumbnailState>;
  /** The open cloud workspace's id ("" when none). */
  openId: string;
  /** The cloud's group room is reachable. */
  reachable: boolean;
  /** Another tab is the device: its reason, else "". */
  otherTab: string;
  /** A press on workspace row `id` of the section (the File tab's own row press). */
  openRow: (section: CloudSectionView, id: string, open: boolean, keyboard: boolean) => void;
  /** The keyboard goes to the open document's tree row. */
  focusOpenRow: () => void;
  /** The keyboard goes to the canvas. */
  returnFocus: () => void;
}

export interface CloudRecentView {
  rows: RecentRowView[];
  actionsGreyed: string;
  onOpen: (row: RecentRowView, keyboard: boolean) => void;
  onRemove: (row: RecentRowView) => void;
  onClear: (keyboard: boolean) => void;
  onCancel: () => void;
}

/** One section's Recent with its states and actions. */
export function cloudRecentView(section: CloudSectionView, deps: CloudRecentDeps): CloudRecentView {
  const { workspace, cloudOpen, cloud } = deps;
  const tree = workspace.view.rows;
  const receivingWord = (JSON.parse(workspace_tree_words_json()) as { receiving: string }).receiving;
  const rows = section.recent.map((row): RecentRowView => {
    const open = row.workspace === deps.openId;
    const treeRow = open ? tree.find((r) => samePath(r.path, row.file)) : undefined;
    const receiving = open && cloudOpen.receiving !== null && samePath(cloudOpen.receiving.path, row.file);
    const workspaceRow = section.rows.find((r) => r.id === row.workspace);
    const state = recentRowState({
      receiving,
      browser: !isTauri,
      here: open ? awayRows.at(deps.openId, row.file) === null : (workspaceRow?.listHere ?? false),
      reachable: deps.reachable,
      arriving: isTauri && (workspaceRow?.line ?? "") === cloud_list_text("not-on-this-computer"),
    });
    const shownLine =
      state === "receiving"
        ? cloudOpen.receiving?.line || receivingWord
        : state === "not-available-offline"
          ? cloud_open_word("not-available-offline")
          : state === "not-on-this-computer"
            ? cloud_list_text("not-on-this-computer")
            : row.line;
    const stored = deps.recentThumbnails.get(recentThumbnailKey(row.workspace, row.document)) ?? null;
    const thumbnail =
      treeRow === undefined
        ? stored
        : (deps.cloudThumbnails.get(pathKey(treeRow.path)) ??
          workspace.thumbnails.get(thumbnailKey(treeRow.path, treeRow.time)) ??
          workspace.thumbnails.get(pathKey(treeRow.path)) ??
          stored);
    const blocked = state === "not-available-offline" || state === "not-on-this-computer";
    return {
      ...row,
      shownLine,
      stateLabel: cloud_recent_row_name(row.name, row.line, state),
      // The reason sentence, not the state word, is the tooltip and description (20.3, S8).
      greyed:
        state === "not-available-offline"
          ? cloud_not_here_reason(row.name)
          : blocked
            ? shownLine
            : deps.otherTab !== "" && !open
              ? deps.otherTab
              : "",
      cancel: receiving ? (cloudOpen.receiving?.cancelLabel ?? "") : "",
      thumbnail,
    };
  });

  const onOpen = (row: RecentRowView, keyboard: boolean) => {
    const refocus = keyboard ? deps.focusOpenRow : deps.returnFocus;
    const open = row.workspace === deps.openId;
    const treeRow = open ? tree.find((r) => samePath(r.path, row.file)) : undefined;
    const workspaceRow = section.rows.find((r) => r.id === row.workspace);
    const press = recentPress({ workspaceOpen: open, rowInTree: treeRow !== undefined, browser: !isTauri, listHere: workspaceRow?.listHere ?? false });
    switch (press.kind) {
      case "row":
        if (treeRow && cloudOpen.handles(treeRow)) {
          cloudOpen.press(treeRow, refocus);
        } else if (treeRow) {
          workspace.openRow(treeRow, refocus);
        }
        return;
      case "gone":
        // The caught-up list no longer has it: the entry goes and the workspace's row press runs.
        cloud.group()?.remove_recent(row.document, Date.now());
        deps.openRow(section, row.workspace, true, keyboard);
        return;
      case "fetch":
        deps.listFetch.fetch(row.workspace, workspaceRow?.name ?? "", row.file);
        return;
      case "workspace":
        if (isTauri) {
          const folder = cloud.folderOf(row.workspace);
          if (folder !== "") {
            void workspace.openStored(folder, row.file).then((opened) => opened && refocus());
          }
        } else {
          // Here: it opens; not in this browser: the workspace opens with no document and
          // receives this one (20.2).
          void documentsHere(row.workspace).then((here) => {
            if (here.has(row.document)) {
              void workspace.openStored(row.workspace, row.file).then((opened) => opened && refocus());
            } else {
              cloudOpen.openNewest(row.workspace, row.file);
              void workspace.openStored(row.workspace, []);
            }
          });
        }
        return;
    }
  };

  return {
    rows,
    actionsGreyed: deps.otherTab,
    onOpen,
    onRemove: (row) => {
      cloud.group()?.remove_recent(row.document, Date.now());
    },
    onClear: (keyboard) => {
      cloud.group()?.clear_recent(Date.now());
      if (!keyboard) {
        deps.returnFocus();
      }
    },
    onCancel: () => cloudOpen.cancel(),
  };
}
