import { CloudUpload, Folder, FolderOpen, FolderPlus } from "lucide-react";
import { type KeyboardEvent, type ReactNode, useRef, useState } from "react";

import { NewWorkspaceForm } from "@/components/panel/NewWorkspaceForm";
import { SaveToCloudForm } from "@/components/panel/SaveToCloudForm";
import { Button } from "@/components/ui/button";
import { GLYPH } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import type { CloudSectionView } from "@/hooks/useCloudList";
import type { NewWorkspaceApi } from "@/hooks/useNewWorkspace";
import type { SaveToCloudApi } from "@/hooks/useSaveToCloud";
import { keepPlace } from "@/lib/keepPlace";
import { moveTarget, tabStop, typeAheadTarget, typedWord } from "@/lib/listKeys";
import { cloud_list_text, cloud_recent_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** One cloud's section of the File tab (`specs/yccg-cloud` `ux-notes.md` 18.2 and 18.3): the
 * heading with New workspace (browser), the state and full lines, Save to cloud... and the list
 * of the cloud's workspaces. Rows come from the replicas; the words are `cloud_list_text`'s. */
export function CloudSection({
  section,
  browser,
  projectName,
  newWorkspace,
  saveToCloud,
  onOpen,
  failure = "",
  recent,
}: {
  /** The section's Recent (`specs/yccg-cloud` c3, ux-notes 21.1), drawn above the workspace list
   * with a way to move the keyboard into that list; absent when Recent shows nothing. */
  recent?: (focusWorkspaces: () => void) => ReactNode;
  section: CloudSectionView;
  /** A workspace whose list could not be fetched (20.2), "" when none. */
  failure?: string;
  browser: boolean;
  projectName: string;
  newWorkspace: NewWorkspaceApi;
  saveToCloud: SaveToCloudApi;
  onOpen: (id: string, open: boolean, keyboard: boolean) => void;
}) {
  const list = useRef<HTMLUListElement>(null);
  const typing = useRef({ word: "", at: 0 });
  // The one Tab stop follows the roving focus (18.3): the row last focused, else the open one.
  const [focused, setFocused] = useState<string | null>(null);
  const stop = tabStop(
    section.rows.map((row) => row.id),
    focused,
    section.rows.find((row) => row.open)?.id ?? null,
  );
  const greyed = section.newReason !== "";
  const formOpen = newWorkspace.open && browser;
  const saving = saveToCloud.server === section.server;
  // A pressed row keeps its place while the opened workspace's tree grows above the list (N31).
  const kept = useRef<() => void>(() => undefined);
  const hold = (row: HTMLElement) => {
    kept.current();
    kept.current = keepPlace(row);
  };
  const focusRow = (index: number) => {
    list.current?.querySelectorAll<HTMLElement>('[role="option"]')[index]?.focus();
  };
  /** The keys of the list: moves, type-ahead; whether the key was one. */
  const handleKey = (event: KeyboardEvent, index: number): boolean => {
    const target = moveTarget(event.key, index, section.rows.length);
    if (target !== null) {
      event.preventDefault();
      focusRow(target);
      return true;
    }
    const now = event.timeStamp;
    const word = typedWord(typing.current.word, event.key, now - typing.current.at, event.ctrlKey || event.metaKey || event.altKey);
    if (word === null) {
      return false;
    }
    typing.current = { word, at: now };
    const found = typeAheadTarget(
      section.rows.map((row) => row.name),
      index,
      word,
    );
    if (found >= 0) {
      event.preventDefault();
      focusRow(found);
    }
    return true;
  };
  return (
    <section aria-label={section.name} className="mt-3 flex flex-col">
      <div className="flex h-7 items-center justify-between gap-2">
        <Tooltip side="left" content={section.shown}>
          <h3 className="min-w-0 truncate text-sm font-semibold text-[var(--toolbar-icon)]">{section.shown}</h3>
        </Tooltip>
        {browser ? (
          <Tooltip side="left" content={greyed ? section.newReason : cloud_list_text("new-workspace")}>
            <button
              type="button"
              aria-label={cloud_list_text("new-workspace")}
              data-new-workspace=""
              aria-disabled={greyed || undefined}
              aria-description={greyed ? section.newReason : undefined}
              className="flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-disabled:opacity-40 pointer-coarse:size-9"
              onClick={() => {
                if (!greyed) {
                  saveToCloud.cancel();
                  newWorkspace.press();
                }
              }}
            >
              <FolderPlus {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
      {section.stateLine !== "" ? (
        <p role="status" aria-live="polite" className="text-xs text-[var(--panel-muted-fg)]">
          {section.stateLine}
        </p>
      ) : null}
      {section.fullLines.map((line) =>
        line.alert ? (
          <AlertLine key={line.text}>{line.text}</AlertLine>
        ) : (
          <p key={line.text} role="status" className="text-xs text-[var(--panel-muted-fg)]">
            {line.text}
          </p>
        ),
      )}
      {formOpen ? <NewWorkspaceForm api={newWorkspace} /> : null}
      {section.save.shown && !saving && !formOpen ? (
        <Tooltip side="left" content={section.save.reason || cloud_list_text("save-to-cloud")}>
          <Button
            icon={CloudUpload}
            className="mt-2 w-full"
            aria-description={section.save.reason || section.shown}
            aria-disabled={section.save.reason !== "" || undefined}
            onClick={() => {
              if (section.save.reason === "") {
                newWorkspace.cancel("none");
                saveToCloud.open(section.server, projectName, section.pickDefault);
              }
            }}
          >
            {cloud_list_text("save-to-cloud")}
          </Button>
        </Tooltip>
      ) : null}
      {saving ? <SaveToCloudForm api={saveToCloud} cloud={section.shown} project={projectName} rows={section.pick} /> : null}
      {recent ? recent(() => focusRow(Math.max(stop, 0))) : null}
      {recent && section.rows.length > 0 ? (
        <p className="mt-3 text-xs font-semibold text-[var(--toolbar-icon)]">{cloud_recent_text("workspaces-caption")}</p>
      ) : null}
      {section.rows.length > 0 ? (
        <ul ref={list} role="listbox" aria-label={section.name} className="mt-2 flex flex-col">
          {section.rows.map((row, index) => (
            <li
              key={row.id}
              role="option"
              aria-selected={row.open}
              aria-label={row.label}
              aria-disabled={row.greyed !== "" || undefined}
              aria-description={row.greyed !== "" ? row.greyed : undefined}
              aria-busy={row.busy || undefined}
              tabIndex={index === stop ? 0 : -1}
              onFocus={() => setFocused(row.id)}
              className={`flex h-11 cursor-default items-center gap-2 rounded-[5px] px-1 outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-12 ${
                row.open ? "bg-[color-mix(in_srgb,var(--editor-accent)_14%,transparent)]" : "hover:bg-[var(--editor-accent-hover)]"
              } ${row.greyed !== "" ? "opacity-40" : ""}`}
              onClick={(event) => {
                if (!row.openable) return;
                hold(event.currentTarget);
                onOpen(row.id, row.open, event.detail === 0);
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  if (!row.openable) return;
                  hold(event.currentTarget);
                  onOpen(row.id, row.open, true);
                } else {
                  handleKey(event, index);
                }
              }}
            >
              {row.open ? <FolderOpen {...GLYPH} aria-hidden /> : <Folder {...GLYPH} aria-hidden />}
              <Tooltip side="left" content={row.tooltip}>
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="flex items-baseline justify-between gap-2">
                    <span className={`min-w-0 truncate text-sm text-[var(--toolbar-icon)] ${row.open ? "font-semibold" : ""}`}>{row.name}</span>
                    <span className="text-xs text-[var(--panel-muted-fg)]">{row.count}</span>
                  </span>
                  <span className="truncate text-xs text-[var(--panel-muted-fg)]">{row.line}</span>
                </span>
              </Tooltip>
            </li>
          ))}
        </ul>
      ) : null}
      {failure !== "" ? <AlertLine className="mt-1">{failure}</AlertLine> : null}
    </section>
  );
}
