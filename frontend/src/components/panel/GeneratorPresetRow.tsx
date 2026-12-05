import { BookmarkPlus, Check, ChevronDown, ChevronUp, Pencil, Save, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";

import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { Checkbox } from "@/components/ui/checkbox";
import { IconButton } from "@/components/ui/icon-button";
import { RenameField } from "@/components/ui/rename-field";
import { Tooltip } from "@/components/ui/tooltip";
import type { GeneratorPresetsApi } from "@/hooks/useGeneratorPresets";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { librarySyncOn } from "@/lib/librarySyncView";

/** How long an armed Update or Delete waits for its second press (the Inline delete confirm). */
const ARMED_MS = 4000;
const RING = "outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

type Armed = { id: string; what: "update" | "delete"; keep: boolean } | null;

/**
 * The preset row of the Generator block (`specs/0151-generator-ui-polish` slice 3, UX notes P1 to
 * P7): the preset button with the Trace "Custom" rule, Save as preset, and the inline list of the
 * kind's presets (pick applies; Rename F2, Update U, sync S, Delete as row keys, not Tab stops).
 * The caller keys it by the block's kind, so the list closes when the kind changes.
 */
export function GeneratorPresetRow({
  api,
  library,
  onReturnFocus,
}: {
  api: GeneratorPresetsApi;
  library?: LibrarySyncApi;
  onReturnFocus: () => void;
}) {
  const { row } = api;
  const [open, setOpen] = useState(false);
  const [focused, setFocused] = useState(0);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");
  const [renameError, setRenameError] = useState<string | null>(null);
  const [armed, setArmed] = useState<Armed>(null);
  const keepDefault = api.row?.keepDefault ?? true;
  const [keepContent, setKeepContent] = useState(keepDefault);
  // The default follows the code: a Wi-Fi code starts without its content (criterion 11b).
  const [seenDefault, setSeenDefault] = useState(keepDefault);
  if (seenDefault !== keepDefault) {
    setSeenDefault(keepDefault);
    setKeepContent(keepDefault);
  }
  const listId = useId();
  const buttonRef = useRef<HTMLButtonElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!armed) return;
    const timer = window.setTimeout(() => setArmed(null), ARMED_MS);
    return () => window.clearTimeout(timer);
  }, [armed]);

  if (!row) {
    return null;
  }
  const rows = row.rows;
  const view = library?.view ?? null;

  const close = (focusButton: boolean) => {
    setOpen(false);
    setRenaming(null);
    setArmed(null);
    if (focusButton) buttonRef.current?.focus();
  };
  const startRename = (id: string, name: string) => {
    setRenaming(id);
    setRenameText(name);
    setRenameError(null);
  };
  const commitRename = () => {
    if (renaming === null) return;
    if (renameText.trim() === "") {
      setRenaming(null);
      return;
    }
    const error = api.rename(renaming, renameText);
    if (error === null) {
      setRenaming(null);
      listRef.current?.focus();
    } else {
      setRenameError(error);
    }
  };
  const save = () => {
    const saved = api.save("", keepContent);
    if (saved === null) return;
    // The list opens with the new row in rename, the automatic name selected (UX notes P4.2).
    setOpen(true);
    startRename(saved.id, saved.name);
  };
  const pick = (id: string, keyboard: boolean) => {
    api.apply(id);
    setOpen(false);
    if (keyboard) buttonRef.current?.focus();
    else onReturnFocus();
  };
  const press = (id: string, what: "update" | "delete", content: boolean) => {
    if (armed?.id === id && armed.what === what) {
      setArmed(null);
      if (what === "delete") api.remove(id);
      else api.update(id, armed.keep);
      return;
    }
    // A preset saved without content gets content only when ticked in the confirm.
    setArmed({ id, what, keep: content });
  };
  const onListKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (renaming !== null) return;
    const current = rows[focused];
    const move = (to: number) => {
      event.preventDefault();
      setFocused(Math.max(0, Math.min(rows.length - 1, to)));
    };
    switch (event.key) {
      case "ArrowDown":
        return move(focused + 1);
      case "ArrowUp":
        return move(focused - 1);
      case "Home":
        return move(0);
      case "End":
        return move(rows.length - 1);
      case "PageDown":
        return move(focused + 5);
      case "PageUp":
        return move(focused - 5);
      case "Escape":
        event.preventDefault();
        event.stopPropagation();
        return close(true);
      case "Enter":
      case " ":
        if (current) {
          event.preventDefault();
          pick(current.id, true);
        }
        return;
      case "F2":
        if (current) {
          event.preventDefault();
          startRename(current.id, current.name);
        }
        return;
      case "u":
      case "U":
        if (current) {
          event.preventDefault();
          press(current.id, "update", current.content);
        }
        return;
      case "s":
      case "S":
        if (current && library && view) {
          event.preventDefault();
          library.switch("generator_preset", current.id, !librarySyncOn(view, "generator_presets", current.id));
        }
        return;
      case "Delete":
        if (current) {
          event.preventDefault();
          press(current.id, "delete", current.content);
        }
        return;
    }
  };

  return (
    <div className="flex flex-col gap-1" data-generator-presets>
      <div className="flex items-center gap-1">
        <Tooltip side="left" content="Preset">
          <button
            ref={buttonRef}
            type="button"
            aria-expanded={open}
            aria-controls={listId}
            aria-label={`Preset, ${row.label}`}
            onClick={() => {
              setFocused(Math.max(0, rows.findIndex((r) => r.id === row.applied)));
              setOpen(!open);
            }}
            className={`flex h-7 w-[212px] items-center justify-between rounded-[5px] border border-[var(--field-border)] bg-white px-2 text-sm ${RING}`}
          >
            <span className="truncate">{row.label}</span>
            {open ? <ChevronUp size={16} aria-hidden /> : <ChevronDown size={16} aria-hidden />}
          </button>
        </Tooltip>
        <Tooltip side="left" content="Save as preset">
          <IconButton icon={BookmarkPlus} aria-label="Save as preset" onClick={save} />
        </Tooltip>
      </div>
      {row.content ? (
        <label className="flex items-center gap-2 text-xs text-[var(--panel-muted-fg)]">
          <Checkbox checked={keepContent} aria-label="Keep the content" onClick={() => setKeepContent(!keepContent)} />
          Keep the content
        </label>
      ) : null}
      {api.notice ? (
        <p role={api.notice.alert ? "alert" : "status"} className="text-xs text-[var(--panel-muted-fg)]">
          {api.notice.text}
        </p>
      ) : null}
      {open ? (
        <div className="flex w-[244px] flex-col">
          {library && !view ? (
            <p role="status" className="py-1 text-xs text-[var(--panel-muted-fg)]">
              Pair a device to sync generator presets.
            </p>
          ) : null}
          {rows.length === 0 ? (
            <p role="status" className="flex h-7 items-center text-xs text-[var(--panel-muted-fg)]">
              {row.empty}
            </p>
          ) : (
            <div
              ref={listRef}
              id={listId}
              role="listbox"
              aria-label={row.listName}
              aria-activedescendant={rows[focused] ? `${listId}-${rows[focused].id}` : undefined}
              tabIndex={0}
              onKeyDown={onListKey}
              className={`max-h-[220px] overflow-y-auto ${RING}`}
            >
              {rows.map((item, index) => {
                const applied = item.id === row.applied;
                const on = librarySyncOn(view, "generator_presets", item.id);
                const armedHere = armed?.id === item.id ? armed : null;
                return (
                  <div
                    key={item.id}
                    id={`${listId}-${item.id}`}
                    role="option"
                    aria-selected={applied}
                    onMouseDown={(event) => event.preventDefault()}
                    onClick={() => {
                      setFocused(index);
                      if (renaming !== item.id) pick(item.id, false);
                    }}
                    className={`flex min-h-11 items-center gap-1 px-1 hover:bg-[var(--editor-accent-hover)] ${
                      applied ? "border-l-[3px] border-[var(--accent)] bg-[var(--value-fill)]" : ""
                    } ${index === focused ? "ring-1 ring-inset ring-[var(--editor-accent)]" : ""} ${
                      armedHere?.what === "delete" ? "bg-[var(--destructive-soft)]" : ""
                    }`}
                  >
                    <span className="flex w-4 shrink-0 justify-center">
                      {applied ? <Check size={16} aria-hidden /> : null}
                    </span>
                    <div className="flex min-w-0 flex-1 flex-col">
                      {renaming === item.id ? (
                        <RenameField
                          autoFocus
                          value={renameText}
                          maxLength={60}
                          invalid={renameError !== null}
                          aria-label={`Rename ${item.name}`}
                          onFocus={(event) => event.currentTarget.select()}
                          onClick={(event) => event.stopPropagation()}
                          onChange={(event) => {
                            setRenameText(event.target.value);
                            setRenameError(null);
                          }}
                          onBlur={commitRename}
                          onKeyDown={(event) => {
                            event.stopPropagation();
                            if (event.key === "Enter") commitRename();
                            if (event.key === "Escape") {
                              setRenaming(null);
                              listRef.current?.focus();
                            }
                          }}
                        />
                      ) : (
                        <Tooltip side="left" content={<><div>{item.name}</div><div>{item.line}</div></>}>
                          <span className="truncate text-sm">{item.name}</span>
                        </Tooltip>
                      )}
                      <span className="truncate text-xs text-[var(--panel-muted-fg)]">
                        {renaming === item.id && renameError ? renameError : armedHere?.what === "delete"
                          ? `Press again to delete preset ${item.name}.`
                          : armedHere?.what === "update"
                            ? `Press again to overwrite preset ${item.name} with the current values.`
                            : item.content && on
                              ? `${item.line} · contains the code text`
                              : item.line}
                      </span>
                      {armedHere?.what === "update" && row.content ? (
                        <label
                          className="flex items-center gap-2 text-xs"
                          onClick={(event) => event.stopPropagation()}
                        >
                          <Checkbox
                            checked={armedHere.keep}
                            aria-label="Keep the content"
                            onClick={() => setArmed({ ...armedHere, keep: !armedHere.keep })}
                          />
                          Keep the content
                        </label>
                      ) : null}
                    </div>
                    <span className="flex shrink-0" onClick={(event) => event.stopPropagation()}>
                      <IconButton icon={Pencil} tabIndex={-1} aria-label={`Rename ${item.name}`} className="h-7 w-6"
                        onClick={() => startRename(item.id, item.name)} />
                      <IconButton icon={Save} tabIndex={-1} aria-label={`Update ${item.name}`} className="h-7 w-6"
                        onClick={() => press(item.id, "update", item.content)} />
                      {library ? (
                        <LibrarySyncToggle
                          name={item.name}
                          on={on}
                          view={view}
                          slot="flex h-7 w-6"
                          onToggle={() => library.switch("generator_preset", item.id, !on)}
                        />
                      ) : null}
                      <IconButton icon={Trash2} tabIndex={-1} aria-label={`Delete ${item.name}`} className="h-7 w-6"
                        onClick={() => press(item.id, "delete", item.content)} />
                    </span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      ) : null}
    </div>
  );
}
