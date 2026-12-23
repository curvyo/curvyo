// One row of the workspace tree (`specs/0095-workspace` ux-notes sections 3 and 6; `specs/yccg-cloud`
// ux-notes 20.2 to 20.8): a folder or a document with its thumbnail, its line 2, its state button
// and its actions.

import { ChevronDown, ChevronRight, Copy, FilePlus, FileText, Folder, Trash2, TriangleAlert } from "lucide-react";
import { GLYPH } from "@/components/ui/looks";

import { WorkspaceNameField } from "@/components/panel/WorkspaceNameField";
import { Tooltip } from "@/components/ui/tooltip";
import type { ReceivingView } from "@/hooks/useCloudOpen";
import type { ThumbnailState, WorkspaceApi } from "@/hooks/useWorkspace";
import { cloud_not_here_reason, cloud_open_word } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { type WorkspaceRowData, indentPx, samePath, targetFolder } from "@/lib/workspaceRows";

/** The cells of a document row reached with Right (ux-notes section 3); a receiving row's only
 * cell is Cancel (`specs/yccg-cloud` 20.11). */
export type Cell = "row" | "duplicate" | "delete" | "cancel";

/** The outlined text button of a row's state (0095's Download again and Cancel; Recent's Cancel). */
export const STATE_BUTTON_CLASS =
  "h-6 shrink-0 rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] bg-transparent px-1.5 text-xs text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9";

const ICON_BUTTON =
  "flex size-6 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

interface TreeRowProps {
  row: WorkspaceRowData;
  index: number;
  top: number;
  height: number;
  tabbable: boolean;
  cell: Cell;
  open: boolean;
  cut: boolean;
  dropTarget: boolean;
  thumbnail: ThumbnailState | null;
  workspace: WorkspaceApi;
  /** This row's document is being received (`specs/yccg-cloud` 20.2), else `null`. */
  receiving: ReceivingView | null;
  onCancel: () => void;
  onFocus: (cell: Cell) => void;
  onPress: (event: React.MouseEvent) => void;
  onDragStart: (event: React.PointerEvent) => void;
  /** Puts the focus back on the tree's focused row (after a rename). */
  refocus: () => void;
}

/** One row: a folder (32 px) or a document (44 px, 64 px outside a shared workspace) with its
 * thumbnail and actions. */
export function TreeRow({
  row,
  index,
  top,
  height,
  tabbable,
  cell,
  open,
  cut,
  dropTarget,
  thumbnail,
  workspace,
  receiving,
  onCancel,
  onFocus,
  onPress,
  onDragStart,
  refocus,
}: TreeRowProps) {
  const renaming = workspace.naming?.mode === "rename" && samePath(workspace.naming.path, row.path);
  const unreadable = thumbnail?.kind === "unreadable" ? thumbnail.text : null;
  const folder = row.kind === "folder";
  return (
    <div
      role="row"
      data-ws-row={index}
      data-ws-folder={folder ? JSON.stringify(row.path) : undefined}
      tabIndex={tabbable && cell === "row" ? 0 : -1}
      aria-level={row.level}
      aria-posinset={row.posinset}
      aria-setsize={row.setsize}
      aria-rowindex={index + 1}
      aria-expanded={folder ? row.expanded : undefined}
      aria-selected={open}
      aria-busy={receiving ? true : undefined}
      aria-label={unreadable ? `${row.name}, document, ${unreadable}` : row.label}
      aria-description={row.state === "unavailable" ? cloud_not_here_reason(row.name) : row.state === "stuck" ? cloud_open_word("not-in-sync-reason") : undefined}
      onFocus={(event) => {
        if (event.target === event.currentTarget) {
          onFocus("row");
        }
      }}
      onClick={onPress}
      onDoubleClick={(event) => {
        if ((event.target as HTMLElement).closest("[data-ws-name]")) {
          workspace.startNaming({ mode: "rename", path: [...row.path], initial: row.name, error: "" });
        }
      }}
      onPointerDown={(event) => {
        if (event.button === 0 && !renaming) {
          onDragStart(event);
        }
      }}
      className={`group absolute right-0 left-0 flex items-center gap-2 rounded-[5px] pr-1 outline-none select-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-inset ${
        open ? "bg-[color-mix(in_srgb,var(--editor-accent)_14%,transparent)] font-semibold" : "hover:bg-[var(--editor-accent-hover)]"
      } ${dropTarget ? "outline outline-[1.5px] outline-[var(--editor-accent)]" : ""} ${renaming ? "z-10 bg-[var(--toolbar-bg)]" : ""}`}
      style={{ top, height, paddingLeft: indentPx(row.level) + 4, opacity: cut ? 0.55 : 1 }}
    >
      {open ? <span aria-hidden className="absolute top-1 bottom-1 left-0 w-[3px] rounded-full bg-[var(--editor-accent)]" /> : null}
      {folder ? (
        <>
          <span aria-hidden className="flex text-[var(--toolbar-icon)]">
            {row.expanded ? <ChevronDown {...GLYPH} /> : <ChevronRight {...GLYPH} />}
          </span>
          <span aria-hidden className="flex text-[var(--toolbar-icon)]">
            <Folder {...GLYPH} />
          </span>
        </>
      ) : (
        <Thumbnail state={thumbnail} />
      )}
      <div className="flex min-w-0 flex-1 flex-col justify-center">
        {renaming && workspace.naming?.mode === "rename" ? (
          <WorkspaceNameField
            label={`Rename ${row.name}`}
            initial={workspace.naming.initial}
            error={workspace.naming.error}
            onCommit={async (text) => {
              const refusal = await workspace.commitName(text);
              if (refusal === "") {
                requestAnimationFrame(refocus);
              }
              return refusal;
            }}
            onCancel={() => {
              workspace.cancelNaming();
              refocus();
            }}
          />
        ) : (
          <span data-ws-name="" title={row.name} className="truncate text-sm text-[var(--toolbar-icon)]">
            {row.name}
          </span>
        )}
        {!folder && !renaming ? (
          <span className="truncate text-xs font-normal text-[var(--panel-muted-fg)]">{unreadable ?? (receiving?.line || row.time)}</span>
        ) : null}
        {row.state === "outside" && !renaming ? (
          <span className="mt-0.5 flex">
            <StateButton
              label={`Add ${row.name} to workspace`}
              text="Add to workspace"
              onPress={() => workspace.addToWorkspace(row.path)}
            />
          </span>
        ) : null}
      </div>
      {folder ? (
        <>
          <span className="text-xs font-normal text-[var(--panel-muted-fg)]">{row.count}</span>
          <span className="hidden group-hover:flex group-focus-within:flex">
            <RowButton
              label={`New document in ${row.name}`}
              cellName={null}
              tabbable={false}
              onPress={() => workspace.startNaming({ mode: "new-document", folder: targetFolder(row), error: "" })}
            >
              <FilePlus {...GLYPH} aria-hidden />
            </RowButton>
          </span>
        </>
      ) : row.state === "outside" ? null : receiving ? (
        <StateButton
          label={receiving.cancelLabel}
          text={cloud_open_word("cancel")}
          cellName="cancel"
          tabbable={tabbable && cell === "cancel"}
          onFocus={() => onFocus("cancel")}
          onPress={onCancel}
        />
      ) : row.state === "missing" || row.state === "stuck" ? (
        <StateButton
          label={`Download ${row.name} again`}
          text="Download again"
          onPress={() => workspace.downloadAgain(row.state === "stuck" ? row.path : undefined)}
        />
      ) : (
        <span className={`${open || tabbable ? "flex" : "hidden group-hover:flex"} w-[52px] shrink-0 justify-end gap-1`}>
          <RowButton
            label={`Duplicate ${row.name}`}
            cellName="duplicate"
            tabbable={tabbable && cell === "duplicate"}
            disabled={row.state === "away" || row.state === "unavailable" ? cloud_not_here_reason(row.name) : ""}
            onFocus={() => onFocus("duplicate")}
            onPress={() => workspace.duplicate(row.path)}
          >
            <Copy {...GLYPH} aria-hidden />
          </RowButton>
          <RowButton
            label={`Delete ${row.name}`}
            cellName="delete"
            tabbable={tabbable && cell === "delete"}
            onFocus={() => onFocus("delete")}
            onPress={() => workspace.askDelete(row.path)}
          >
            <Trash2 {...GLYPH} aria-hidden />
          </RowButton>
        </span>
      )}
    </div>
  );
}

/** The text button of a shared row's state (`ux-notes.md` sections 3 and 6): Add to workspace
 * on a third line of a file outside it (the row grows to 64 px), Download again in the action
 * slot of a missing document **(Proposal)**. */
function StateButton({
  label,
  text,
  cellName,
  tabbable = false,
  onFocus,
  onPress,
}: {
  label: string;
  text: string;
  /** The cell Right reaches (a receiving row's Cancel), else none. */
  cellName?: "cancel";
  tabbable?: boolean;
  onFocus?: () => void;
  onPress: () => void;
}) {
  return (
    <button
      type="button"
      role="gridcell"
      data-ws-cell={cellName}
      tabIndex={tabbable ? 0 : -1}
      aria-label={label}
      onFocus={onFocus}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => {
        event.stopPropagation();
        onPress();
      }}
      className={STATE_BUTTON_CLASS}
    >
      {text}
    </button>
  );
}

function RowButton({
  label,
  cellName,
  tabbable,
  disabled = "",
  onFocus,
  onPress,
  children,
}: {
  label: string;
  cellName: "duplicate" | "delete" | null;
  tabbable: boolean;
  /** Why it does nothing now (`aria-disabled` with the reason), "" when it acts. */
  disabled?: string;
  onFocus?: () => void;
  onPress: () => void;
  children: React.ReactNode;
}) {
  return (
    <Tooltip side="left" content={disabled !== "" ? disabled : label}>
      <button
        type="button"
        role="gridcell"
        data-ws-cell={cellName ?? undefined}
        tabIndex={tabbable ? 0 : -1}
        aria-label={label}
        aria-disabled={disabled !== "" || undefined}
        aria-description={disabled !== "" ? disabled : undefined}
        onFocus={onFocus}
        onPointerDown={(event) => event.stopPropagation()}
        onClick={(event) => {
          event.stopPropagation();
          if (disabled === "") {
            onPress();
          }
        }}
        className={`${ICON_BUTTON} aria-disabled:opacity-40`}
      >
        {children}
      </button>
    </Tooltip>
  );
}

/** The 40 x 28 thumbnail, its placeholder, or the mark of a file that cannot be read. */
export function Thumbnail({ state }: { state: ThumbnailState | null }) {
  return (
    <span
      aria-hidden
      className="flex h-7 w-10 shrink-0 items-center justify-center overflow-hidden rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] bg-[var(--canvas-bg)] text-[var(--toolbar-icon)]"
    >
      {state?.kind === "unreadable" ? (
        <TriangleAlert {...GLYPH} />
      ) : state?.kind === "thumbnail" && state.url ? (
        <img src={state.url} alt="" draggable={false} className="h-full w-full object-contain" />
      ) : (
        <FileText {...GLYPH} />
      )}
    </span>
  );
}
