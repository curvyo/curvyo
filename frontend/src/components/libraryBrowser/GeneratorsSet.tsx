// The Library's built-in Generators set (`specs/0151-generator-ui-polish` criteria 20, 22 and 29,
// UX notes P9, ADR 0105 decision 10): a tile per generator kind with the maker's presets under it,
// built from the session (never a scanned source). A press or Enter on a tile places one object
// with the values last used, on a preset row with the preset's values, at the visible centre,
// selected, one undo step; nothing is armed and the tool stays. Rename (F2) and the armed Delete
// work here too; a preset of a kind this build lacks is greyed with its reason.
import { Pencil, Trash2 } from "lucide-react";
import { useEffect, useMemo, useState } from "react";

import { IconButton } from "@/components/ui/icon-button";
import { RenameField } from "@/components/ui/rename-field";
import { SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { flushGeneratorPresetWrites } from "@/lib/generatorPresetsFile";
import { decodeGeneratorTiles, presetError } from "@/lib/generatorPresetsView";
import type { LoadContext } from "@/lib/libraryLoad";

const ARMED_MS = 4000;
const RING = "outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]";

export function GeneratorsSet({ getSession, sync, showNotice, version }: LoadContext & { version: number }) {
  const [revision, setRevision] = useState(0);
  const [armed, setArmed] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<{ id: string; text: string; error: string | null } | null>(null);
  const tiles = useMemo(() => {
    void revision;
    void version;
    const session = getSession();
    return session ? decodeGeneratorTiles(session.library_generators_json()) : [];
  }, [getSession, revision, version]);
  useEffect(() => {
    if (armed === null) return;
    const timer = window.setTimeout(() => setArmed(null), ARMED_MS);
    return () => window.clearTimeout(timer);
  }, [armed]);

  const changed = () => {
    const session = getSession();
    setRevision((n) => n + 1);
    sync();
    if (session) {
      void flushGeneratorPresetWrites(session).then((failure) => {
        if (failure !== null) showNotice(failure, 5000, "canvas", "alert");
        setRevision((n) => n + 1);
      });
    }
  };
  const place = (kind: string, preset: string | null) => {
    const reason = getSession()?.place_from_library(kind, preset ?? "", false, 0, 0) ?? "";
    if (reason !== "") showNotice(reason, 3000, "canvas", "status");
    sync();
  };
  const commitRename = () => {
    if (!renaming) return;
    if (renaming.text.trim() === "") {
      setRenaming(null);
      return;
    }
    const error = presetError(getSession()?.rename_generator_preset(renaming.id, renaming.text, Date.now()) ?? "");
    if (error === null) {
      setRenaming(null);
      changed();
    } else {
      setRenaming({ ...renaming, error });
    }
  };

  return (
    <section aria-label="Generators" className="flex flex-col gap-2 p-3" data-library-generators>
      <h3 className={SECTION_HEADING}>Generators</h3>
      <ul className="flex flex-col gap-2">
        {tiles.map((tile) => (
          <li key={tile.kind || "unavailable"} className="flex flex-col">
            {tile.kind ? (
              <Tooltip side="left" content={tile.disabled ?? tile.label}>
              <button
                type="button"
                aria-disabled={tile.disabled !== null || undefined}
                aria-description={tile.disabled ?? undefined}
                onClick={() => (tile.disabled ? showNotice(tile.disabled, 3000, "canvas", "status") : place(tile.kind, null))}
                className={`flex h-8 items-center rounded-[5px] px-2 text-left text-sm hover:bg-[var(--editor-accent-hover)] ${RING} ${
                  tile.disabled ? "opacity-40" : ""
                }`}
              >
                {tile.label}
              </button>
              </Tooltip>
            ) : (
              <p className="px-2 text-xs text-[var(--panel-muted-fg)]">{tile.label}</p>
            )}
            {tile.presets.map((preset) => {
              const disabled = preset.disabled ?? tile.disabled;
              return (
                <div
                  key={preset.id}
                  className={`ml-4 flex min-h-11 items-center gap-1 rounded-[5px] ${
                    armed === preset.id ? "bg-[var(--destructive-soft)]" : ""
                  }`}
                >
                  {renaming?.id === preset.id ? (
                    <div className="flex min-w-0 flex-1 flex-col">
                      <RenameField
                        autoFocus
                        value={renaming.text}
                        maxLength={60}
                        invalid={renaming.error !== null}
                        aria-label={`Rename ${preset.name}`}
                        onChange={(event) => setRenaming({ ...renaming, text: event.target.value, error: null })}
                        onBlur={commitRename}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") commitRename();
                          if (event.key === "Escape") setRenaming(null);
                        }}
                      />
                      {renaming.error ? <span className="text-xs">{renaming.error}</span> : null}
                    </div>
                  ) : (
                    <button
                      type="button"
                      aria-disabled={disabled !== null || undefined}
                      aria-description={disabled ?? undefined}
                      onClick={() => (disabled ? showNotice(disabled, 3000, "canvas", "status") : place(tile.kind, preset.id))}
                      onKeyDown={(event) => {
                        if (event.key === "F2") {
                          event.preventDefault();
                          setRenaming({ id: preset.id, text: preset.name, error: null });
                        } else if (event.key === "Delete") {
                          event.preventDefault();
                          if (armed === preset.id) {
                            getSession()?.delete_generator_preset(preset.id);
                            setArmed(null);
                            changed();
                          } else {
                            setArmed(preset.id);
                          }
                        }
                      }}
                      className={`flex min-w-0 flex-1 flex-col items-start px-2 text-left ${RING} ${disabled ? "opacity-40" : ""}`}
                    >
                      <span className="w-full truncate text-sm">{preset.name}</span>
                      <span className="w-full truncate text-xs text-[var(--panel-muted-fg)]">
                        {armed === preset.id ? `Press again to delete preset ${preset.name}.` : (disabled ?? preset.line)}
                      </span>
                    </button>
                  )}
                  <IconButton icon={Pencil} tabIndex={-1} aria-label={`Rename ${preset.name}`} className="h-7 w-6"
                    onClick={() => setRenaming({ id: preset.id, text: preset.name, error: null })} />
                  <IconButton icon={Trash2} tabIndex={-1} aria-label={`Delete ${preset.name}`} className="h-7 w-6"
                    onClick={() => {
                      if (armed === preset.id) {
                        getSession()?.delete_generator_preset(preset.id);
                        setArmed(null);
                        changed();
                      } else {
                        setArmed(preset.id);
                      }
                    }} />
                </div>
              );
            })}
          </li>
        ))}
      </ul>
    </section>
  );
}
