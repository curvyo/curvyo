import { CircleAlert, Copy, FileInput, FileOutput, ListPlus, ListX, PencilLine, Pipette, Plus, SquarePlus, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import type { KeyboardEvent } from "react";

import { FileNoticeSlot } from "@/components/panel/FileNoticeSlot";
import { PaletteButton } from "@/components/panel/PaletteButton";
import { ControlButton } from "@/components/panel/PaletteControlButton";
import { PaletteListBox } from "@/components/panel/PaletteListBox";
import { SwatchGrid } from "@/components/panel/SwatchGrid";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { ActionNotice } from "@/components/ui/notice";
import { RenameField } from "@/components/ui/rename-field";
import { Tooltip } from "@/components/ui/tooltip";
import type { ColourBlocksApi } from "@/hooks/useColourBlocks";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import { type ColourSide, type PaletteEntryView, addToMineCause, unreadableSentence } from "@/lib/colourBlocksView";
import { clampPosition } from "@/lib/swatchGridNav";

interface PalettePaneProps {
  side: ColourSide;
  colour: ColourBlocksApi;
  onReturnFocus: () => void;
}

const NO_PALETTE = "No palette";
/** What the buttons act on while no palette is active (they are all greyed). */
const NOTHING: { id: string; name: string; origin: "library"; cause: string; entries: PaletteEntryView[] } = {
  id: "",
  name: "",
  origin: "library",
  cause: "",
  entries: [],
};

/**
 * The Palette tab (`specs/0022-color-management` criteria 13 to 19, 41, 47, 50, 51, UX notes U22 to
 * U24, U31): 224 px in all. The palette button and New palette, then the palette row (Import,
 * Export, Copy, Add to my palettes, Rename, Delete), the grid of the active palette (5 rows, scrolling), and the color
 * row (Add current color, Rename color, Remove color). The palette button opens a list that
 * replaces everything under the chooser row in place. Remove and Delete need a second press.
 */
export function PalettePane({ side, colour, onReturnFocus }: PalettePaneProps) {
  const view = colour.view;
  const pane = useRef<HTMLDivElement>(null);
  const listId = useId();
  const arm = useDeleteArm();
  const [open, setOpen] = useState(false);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [nameEdit, setNameEdit] = useState<number | null>(null);
  const [invalid, setInvalid] = useState("");
  const [announce, setAnnounce] = useState("");
  const [currentCell, setCurrentCell] = useState<{ palette: string; index: number } | null>(null);
  const [reveal, setReveal] = useState<{ index: number; nonce: number } | null>(null);
  const cancelled = useRef(false);
  const addButton = useRef<HTMLButtonElement>(null);
  const paletteButton = useRef<HTMLButtonElement>(null);

  const found = view?.palettes.find((palette) => palette.id === view.active);
  // No palette at all, or none active (after the migration): the buttons say "No palette".
  const active = found ?? NOTHING;
  const none = found === undefined;
  // A project copy or a provided palette is read-only: every edit is inert with its cause (R7, R8).
  const locked = active.origin !== "library";
  // The tab was shown: another window's palettes show (ADR 54aq decision 9).
  const { refresh } = colour;
  useEffect(() => {
    refresh();
  }, [refresh]);
  // Picking into the palette ends when this tab is left, the list opens or the palette changes; what
  // a pick did becomes the current cell and is scrolled into view (UX notes U25).
  const picking = view?.pickTarget === "palette";
  const pickingRef = useRef(false);
  pickingRef.current = picking;
  const { endPalettePick, takePalettePick, notify } = colour;
  // The latest api, so the unmount cleanup below runs once, when the tab is left.
  const latest = useRef(colour);
  latest.current = colour;
  useEffect(
    () => () => {
      if (pickingRef.current) {
        latest.current.endPalettePick();
      }
    },
    [],
  );
  const pickedView = view;
  useEffect(() => {
    const pick = takePalettePick();
    if (!pick || !pickedView?.active) {
      return;
    }
    setCurrentCell({ palette: pickedView.active, index: pick.index });
    setReveal((held) => ({ index: pick.index, nonce: (held?.nonce ?? 0) + 1 }));
    if (!pick.added) {
      notify(side, "Already in the palette");
    }
  }, [pickedView, takePalettePick, notify, side]);
  // A press outside the open list closes it (UX notes U22).
  useEffect(() => {
    if (!open) {
      return undefined;
    }
    const close = (event: PointerEvent) => {
      const target = event.target as Element | null;
      if (!target?.closest(`#${CSS.escape(listId)}, [data-palette-button]`)) {
        setOpen(false);
      }
    };
    window.addEventListener("pointerdown", close, true);
    return () => window.removeEventListener("pointerdown", close, true);
  }, [open, listId]);
  // The entry Remove and Rename color act on; cleared when the palette changes.
  const current =
    currentCell?.palette === active.id && currentCell.index < active.entries.length ? currentCell.index : null;

  if (!view) {
    return null;
  }
  const sideView = view[side];
  const focusSelector = (selector: string) =>
    window.requestAnimationFrame(() => pane.current?.querySelector<HTMLElement>(selector)?.focus());
  const focusCell = (index: number) =>
    window.requestAnimationFrame(() =>
      pane.current?.querySelectorAll<HTMLElement>("[data-swatch-cell]")[index]?.focus(),
    );
  const entryTarget = (index: number) => `entry:${active.id}:${index}`;
  const removeAt = (index: number) => {
    const count = active.entries.length;
    colour.removeEntry(active.id, index);
    const after = count - 1;
    const next = after === 0 ? null : clampPosition(index, after);
    setCurrentCell(next === null ? null : { palette: active.id, index: next });
    if (pane.current?.contains(document.activeElement)) {
      if (next === null) {
        window.requestAnimationFrame(() => addButton.current?.focus());
      } else {
        focusCell(next);
      }
    }
    return "";
  };
  // An arm press is said in the status region; a move said before it must not hide it.
  const pressRemove = (index: number) => {
    setAnnounce("");
    arm.press(entryTarget(index), `Press again to remove ${active.entries[index].hex}`, () => removeAt(index));
  };
  const pressDelete = (id: string) => {
    const palette = view.palettes.find((entry) => entry.id === id);
    if (!palette) {
      return;
    }
    setAnnounce("");
    arm.press(`palette:${id}`, `Press again to delete ${palette.name}`, () => {
      colour.deletePalette(id);
      // The next palette becomes active; keyboard focus goes to the palette button, or to New palette.
      focusSelector(view.palettes.length > 1 ? "[data-palette-button]" : "[data-control=new]");
      return "";
    });
  };
  const armedEntry = arm.armed?.startsWith(`entry:${active.id}:`) ? Number(arm.armed.split(":")[2]) : null;
  const armedPalette = arm.armed?.startsWith("palette:") ? arm.armed.slice("palette:".length) : null;

  const endRename = (id: string) => {
    setRenaming(null);
    setInvalid("");
    focusSelector(view.palettes.some((palette) => palette.id === id) ? "[data-palette-button]" : "[data-control=new]");
  };
  const commitRename = (id: string, typed: string, keepOpen: boolean) => {
    const message = colour.renamePalette(id, typed);
    if (message === "") {
      endRename(id);
    } else if (keepOpen) {
      setInvalid(message);
    } else {
      setRenaming(null);
      setInvalid("");
    }
  };
  const onRenameKey = (event: KeyboardEvent<HTMLInputElement>, id: string) => {
    if (event.key === "Enter") {
      event.preventDefault();
      commitRename(id, event.currentTarget.value, true);
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      cancelled.current = true;
      endRename(id);
    }
    // Every other key stays in the field.
    event.stopPropagation();
  };
  const startRename = () => {
    if (!none && !locked) {
      cancelled.current = false;
      setOpen(false);
      setRenaming(active.id);
    }
  };

  // Rename color: the field replaces the color row (UX notes U24); an empty text clears the name.
  const startNameEdit = (index: number | null) => {
    if (index !== null && !none && !locked) {
      cancelled.current = false;
      setNameEdit(index);
    }
  };
  const endNameEdit = (index: number, byKey: boolean) => {
    setNameEdit(null);
    if (byKey) {
      focusCell(index);
    } else {
      onReturnFocus();
    }
  };
  const commitName = (index: number, text: string) => {
    colour.setEntryName(active.id, index, text.trim());
  };

  const capCause = view.atCap ? "Delete a palette first" : "";
  const removeCause = none ? NO_PALETTE : locked ? active.cause : current === null ? "No color chosen" : "";
  const nameCause = removeCause;
  const newPalette = () => {
    const id = colour.newPalette();
    if (id !== "") {
      cancelled.current = false;
      setOpen(false);
      setRenaming(id);
      setCurrentCell(null);
    }
  };
  const copyPalette = (fromKey: boolean) => {
    const id = colour.copyPalette(active.id, side);
    // Keyboard focus goes to the palette button; a pointer press returns it to the canvas.
    if (id !== "" && fromKey) {
      focusSelector("[data-palette-button]");
    }
  };

  return (
    <div ref={pane} className="relative flex h-full flex-col" style={{ width: 244 }}>
      {renaming !== null ? (
        <div className="relative h-7">
          <RenameField
            autoFocus
            height={24}
            invalid={invalid !== ""}
            maxLength={32}
            aria-label="Palette name"
            defaultValue={view.palettes.find((palette) => palette.id === renaming)?.name ?? ""}
            className="w-full"
            // Selected once when the field opens; a ref callback would select again on every
            // render and the next keystroke would replace the typed text.
            onFocus={(event) => event.currentTarget.select()}
            onChange={() => setInvalid("")}
            onKeyDown={(event) => onRenameKey(event, renaming)}
            onBlur={(event) => {
              if (cancelled.current) {
                cancelled.current = false;
                return;
              }
              commitRename(renaming, event.currentTarget.value, false);
            }}
          />
          {invalid !== "" ? (
            <ActionNotice refusal maxWidth={244} className="absolute top-full right-0 z-10 mt-1">
              {invalid}
            </ActionNotice>
          ) : null}
        </div>
      ) : (
        <div className="flex h-7 gap-1">
          {view.palettes.length === 0 ? (
            <p className="flex min-w-0 flex-1 items-center text-xs text-[var(--panel-muted-fg)]">No palettes yet.</p>
          ) : (
            <PaletteButton
              buttonRef={paletteButton}
              active={found ?? null}
              open={open}
              listId={listId}
              armed={armedPalette !== null && armedPalette === found?.id}
              onToggle={() => {
                // The list opening ends picking into the palette (UX notes U25).
                if (!open && picking) {
                  endPalettePick();
                }
                setOpen(!open);
              }}
              onRename={startRename}
              onDelete={() => found && !locked && pressDelete(found.id)}
            />
          )}
          <ControlButton
            name="New palette"
            control="new"
            cause={capCause}
            icon={SquarePlus}
            onPress={newPalette}
            onReturnFocus={onReturnFocus}
          />
        </div>
      )}
      {open && renaming === null ? (
        <div className="mt-2">
          <PaletteListBox
            id={listId}
            palettes={view.palettes}
            active={view.active}
            onPick={(id, fromKey) => {
              if (picking) {
                endPalettePick();
              }
              colour.selectPalette(id);
              setOpen(false);
              setCurrentCell(null);
              if (fromKey) {
                focusSelector("[data-palette-button]");
              } else {
                onReturnFocus();
              }
            }}
            onClose={(focusButton) => {
              setOpen(false);
              if (focusButton) {
                focusSelector("[data-palette-button]");
              }
            }}
          />
        </div>
      ) : (
        <>
          <div className="mt-2 flex h-7 items-center">
            <div className="flex gap-1">
              <ControlButton
                name="Import palette…"
                cause={capCause}
                icon={FileInput}
                keepFocus
                onPress={(fromKey) => {
                  void colour.importPalette(side).then((id) => {
                    if (id === "") {
                      return;
                    }
                    // A key press lands on the palette button, a pointer press on the canvas.
                    if (fromKey) {
                      focusSelector("[data-palette-button]");
                    } else {
                      onReturnFocus();
                    }
                  });
                }}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Export palette…"
                cause={none ? NO_PALETTE : active.entries.length === 0 ? "The palette is empty" : ""}
                icon={FileOutput}
                keepFocus
                onPress={() => {
                  void colour.exportPalette(side).then((written) => {
                    if (written) {
                      onReturnFocus();
                    }
                  });
                }}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Copy palette"
                cause={none ? NO_PALETTE : capCause}
                icon={Copy}
                onPress={copyPalette}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Add to my palettes"
                cause={addToMineCause(found ?? null, view.atCap)}
                icon={ListPlus}
                onPress={(fromKey) => {
                  const id = colour.addToMyPalettes(active.id, side);
                  if (id !== "" && fromKey) {
                    focusSelector("[data-palette-button]");
                  }
                }}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Rename palette (F2)"
                cause={none ? NO_PALETTE : active.cause}
                icon={PencilLine}
                onPress={startRename}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name={armedPalette === active.id ? `Press again to delete ${active.name}` : "Delete palette"}
                cause={none ? NO_PALETTE : active.cause}
                icon={ListX}
                armed={armedPalette === active.id}
                armTarget={none ? undefined : `palette:${active.id}`}
                onPress={() => pressDelete(active.id)}
                onReturnFocus={onReturnFocus}
              />
            </div>
            <span className="flex min-w-0 flex-1 items-center justify-end text-xs tabular-nums text-[var(--panel-muted-fg)]">
              {view.unreadable > 0 ? (
                <Tooltip side="left" content={unreadableSentence(view.unreadable)}>
                  <span className="flex items-center gap-0.5">
                    <CircleAlert {...SMALL_GLYPH} aria-hidden />
                    <span aria-hidden>{view.unreadable}</span>
                    <span className="sr-only">{unreadableSentence(view.unreadable)}</span>
                  </span>
                </Tooltip>
              ) : null}
            </span>
          </div>
          <div className="mt-[6px]" style={{ height: 120 }}>
            {none ? null : active.entries.length === 0 ? (
              <p className="pt-1 text-xs leading-4 text-[var(--panel-muted-fg)]">No colors in this palette.</p>
            ) : (
              <SwatchGrid
                label={`Colors of ${active.name}`}
                entries={active.entries}
                rows={5}
                editable={!locked}
                current={current}
                reveal={reveal}
                onCurrent={(index) => setCurrentCell({ palette: active.id, index })}
                onApply={(index) => colour.applyEntry(side, active.id, index)}
                onMove={(from, to) => colour.moveEntry(active.id, from, to)}
                onDeleteKey={pressRemove}
                onRenameKey={startNameEdit}
                armTarget={entryTarget}
                armedIndex={armedEntry}
                onAnnounce={setAnnounce}
                onReturnFocus={onReturnFocus}
              />
            )}
          </div>
          {nameEdit !== null && active.entries[nameEdit] ? (
            <div className="mt-[6px] h-7">
              <RenameField
                autoFocus
                height={24}
                maxLength={40}
                aria-label={`Name of ${active.entries[nameEdit].hex}`}
                defaultValue={active.entries[nameEdit].name ?? ""}
                className="w-full"
                onFocus={(event) => event.currentTarget.select()}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    commitName(nameEdit, event.currentTarget.value);
                    endNameEdit(nameEdit, true);
                  } else if (event.key === "Escape") {
                    event.preventDefault();
                    cancelled.current = true;
                    endNameEdit(nameEdit, true);
                  }
                  event.stopPropagation();
                }}
                onBlur={(event) => {
                  if (cancelled.current) {
                    cancelled.current = false;
                    return;
                  }
                  commitName(nameEdit, event.currentTarget.value);
                  setNameEdit(null);
                }}
              />
            </div>
          ) : (
            <div className="mt-[6px] flex h-7 gap-1">
              <ControlButton
                name="Add current color"
                cause={none ? NO_PALETTE : locked ? active.cause : sideView.addCause}
                icon={Plus}
                buttonRef={addButton}
                onPress={() => {
                  const cause = colour.addCurrent(side);
                  if (cause === "") {
                    setAnnounce("");
                    // The new entry is the current cell and is scrolled into view (UX notes U23).
                    const index = active.entries.length;
                    setCurrentCell({ palette: active.id, index });
                    setReveal({ index, nonce: (reveal?.nonce ?? 0) + 1 });
                  }
                }}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Pick color into palette"
                cause={none ? NO_PALETTE : locked ? active.cause : view.pickCause}
                icon={Pipette}
                pressed={picking}
                eyedropper
                onPress={colour.togglePalettePick}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name="Rename color (F2)"
                cause={nameCause}
                icon={PencilLine}
                keepFocus
                onPress={() => startNameEdit(current)}
                onReturnFocus={onReturnFocus}
              />
              <ControlButton
                name={
                  armedEntry !== null && armedEntry === current
                    ? `Press again to remove ${active.entries[armedEntry].hex}`
                    : "Remove color"
                }
                cause={removeCause}
                icon={Trash2}
                armed={armedEntry !== null && armedEntry === current}
                armTarget={current === null ? undefined : entryTarget(current)}
                onPress={() => {
                  if (current !== null) {
                    pressRemove(current);
                  }
                }}
                onReturnFocus={onReturnFocus}
              />
            </div>
          )}
        </>
      )}
      <p role="status" className="sr-only">
        {announce !== "" ? announce : arm.status}
      </p>
      <FileNoticeSlot side={side} colour={colour} />
      {colour.notice !== null && !(colour.fileNotice?.side === side) ? (
        <ActionNotice refusal maxWidth={244} className="absolute top-full right-0 z-10 mt-1">
          {colour.notice}
        </ActionNotice>
      ) : null}
    </div>
  );
}
