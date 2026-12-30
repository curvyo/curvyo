import { ListTree, Route } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { useBarBox } from "@/hooks/useBarBox";
import type { WasmSession } from "@/lib/editorSession";
import { OPERATIONS_VIEW_NAME, TOOLPATH_VIEW_NAME, PAGE_LABEL_TOP, labelControls, operationsToggle, readPages, toolpathToggle } from "@/lib/pages";
import { useDeleteArm, ARM_ZONE } from "@/hooks/useDeleteArm";
import type { MachineProfileRow } from "@/hooks/useWorkbenches";
import { useViewOnly } from "@/lib/viewOnlyStore";
import { textWidth } from "@/lib/textWidth";
import { DeleteButton, MachineButton, PageRename, RenameButton } from "@/components/PageLabelControls";
import { PlayBar } from "@/components/PlayBar";
import { MaterialMarkers } from "@/components/MaterialMarkers";
import { RingLabels } from "@/components/RingLabels";
import { PagePointMarks } from "@/components/PagePointMarks";
import { UserOriginMarks } from "@/components/UserOriginMarks";
import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_PX } from "@/components/ui/looks";
import { KindChip } from "@/components/KindChip";
import { pagesTick, perfPagesCommitted, perfPagesTick, perfRender, perfStart } from "@/lib/perfProbe";
import { watchSession } from "@/lib/sessionWatch";
import { AddPagePlus, type AddPageSource } from "@/components/AddPagePlus";
import { edgeBefore, readSlot } from "@/lib/addPagePlus";
/** What the page label's machine button, Rename and Delete do (`specs/7v46-add-page-plus`
 * criteria 41 to 47); each is an existing session call. */
export interface PageLabelActions {
  /** The machines of the family of an output page's kind (`kind` is the process id). */
  profilesOf: (kind: string) => MachineProfileRow[];
  /** Activates `page`, then picks `profile` on it: one history step "Pick profile". */
  pickMachine: (page: string, profile: string) => void;
  rename: (page: string, name: string) => void;
  /** Deletes the page frame; whether the core did it. */
  remove: (page: string) => boolean;
}

/** Screen-sized page chrome above the un-clipped drawing. Geometry comes from Rust. */
export function PageFrames({
  getSession,
  dropTarget = null,
  onToggleOperationsView,
  onToggleToolpathView,
  addPage,
  labels,
}: {
  getSession: () => WasmSession | null;
  /** The Add page plus at the next slot (`specs/7v46-add-page-plus`); absent: no plus. */
  addPage?: AddPageSource;
  /** The machine button, Rename and Delete of each page label; absent: none. */
  labels?: PageLabelActions;
  /** The laser page a canvas drag of objects is over (its badge is no refusal): frame cue. */
  dropTarget?: string | null;
  /** The Operations view toggle of a laser page's label (`specs/0111` criterion 15). */
  onToggleOperationsView?: (page: string) => void;
  /** The Toolpath view toggle of a laser page's label (`specs/0029` criterion 8). */
  onToggleToolpathView?: (page: string) => void;
}) {
  perfRender("PageFrames");
  const [json, setJson] = useState("[]");
  const [slotJson, setSlotJson] = useState("null");
  const [size, setSize] = useState({ width: 0, height: 0 });
  const frame = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => perfPagesCommitted(), [json]);
  useEffect(() => {
    let previous = "";
    let previousSlot = "null";
    return watchSession(getSession, (session) => {
      const probeStart = perfStart();
      perfPagesTick(true);
      const next = session?.pages_json() ?? "[]";
      const changed = next !== previous;
      if (changed) {
        previous = next;
        setJson(next);
      }
      // The slot is read in the same tick, so pan and zoom move the plus with the frames.
      const slot = session?.add_page_slot_json() ?? "null";
      if (slot !== previousSlot) {
        previousSlot = slot;
        setSlotJson(slot);
      }
      const el = frame.current;
      if (el) setSize((old) => (old.width === el.clientWidth && old.height === el.clientHeight ? old : { width: el.clientWidth, height: el.clientHeight }));
      perfPagesTick(false);
      pagesTick(probeStart, changed);
    });
  }, [getSession]);
  const pages = readPages(json);
  const viewOnly = useViewOnly() !== null;
  const arm = useDeleteArm();
  const [renaming, setRenaming] = useState<string | null>(null);
  const coarse = typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches === true;
  // The page set changing disarms the Delete (criterion 45).
  const ids = pages.map((page) => page.id).join(",");
  const { disarm } = arm;
  useEffect(() => {
    disarm();
  }, [ids, disarm]);
  const [root] = useBarBox();
  const setFrame = useCallback(
    (el: HTMLDivElement | null) => {
      frame.current = el;
      root(el);
    },
    [root],
  );
  // The play bar and the rings belong to the active page while its Toolpath view is pressed.
  const route = pages.find((page) => page.active && page.toolpathView === true);
  return (
    <div
      ref={setFrame}
      className="pointer-events-none absolute inset-0 overflow-hidden"
      data-page-frames=""
    >
      {pages.map((page) => (
        <div
          key={page.id}
          className="absolute"
          style={{
            left: page.screenX,
            top: page.screenY,
            width: page.screenWidth,
            height: page.screenHeight,
            outline: `${page.active ? 2 : 1}px solid var(--toolbar-icon)`,
            outlineOffset: -1,
            outlineColor: page.active
              ? "var(--toolbar-icon)"
              : "color-mix(in srgb, var(--toolbar-icon) 65%, transparent)",
          }}
        >
          {/* The frame cue of a page-row drop (`specs/0099` UX notes §2): 2px outside. */}
          {(page.dropTarget || page.id === dropTarget) && (
            <div
              data-drop-target=""
              aria-hidden
              className="absolute"
              style={{ inset: -4, outline: "2px solid var(--editor-accent)" }}
            />
          )}
          {/* The label is never wider than its frame: the name truncates first, the word goes
              below 96 px, the whole label below 24 px (`specs/0098` UX notes §5). It always sits
              above its frame and moves with the page. */}
          {page.screenWidth >= 24 &&
            (() => {
              const operations = operationsToggle(page) && onToggleOperationsView ? operationsToggle(page) : null;
              const toolpath = toolpathToggle(page) && onToggleToolpathView ? toolpathToggle(page) : null;
              const inView =
                page.screenX + page.screenWidth > 0 && page.screenX < size.width && page.screenY + page.screenHeight > 0 && page.screenY < size.height;
              const word = page.screenWidth >= 96 ? page.kindWord : "";
              // Label controls are mounted only for a page whose frame is in view (UX notes §7.6).
              const controls =
                labels && !viewOnly && inView
                  ? labelControls({
                      width: page.screenWidth,
                      chip: 16 + (word === "" ? 0 : 3 + textWidth(word)),
                      toggles: (operations ? 1 : 0) + (toolpath ? 1 : 0),
                      machineText: page.machine === null ? null : textWidth(page.machine),
                      canDelete: pages.length > 1,
                      coarse,
                    })
                  : null;
              const renamingThis = renaming === page.id && labels !== undefined;
              const armed = arm.armed === page.id;
              return (
                <span
                  data-page-label=""
                  {...{ [ARM_ZONE]: page.id }}
                  className="absolute left-0 isolate flex h-4 max-w-full items-center gap-1.5 whitespace-nowrap text-xs"
                  style={{ color: "var(--toolbar-icon)", top: PAGE_LABEL_TOP }}
                >
                  {armed && (
                    <span aria-hidden className="absolute -inset-x-1 -inset-y-0.5 -z-10 rounded-[5px] bg-[var(--destructive-soft)]" />
                  )}
                  {renamingThis ? (
                    <PageRename
                      name={page.name}
                      width={page.screenWidth}
                      onDone={(name) => {
                        setRenaming(null);
                        if (name !== null) labels.rename(page.id, name);
                        requestAnimationFrame(() =>
                          document.querySelector<HTMLElement>(`[data-page-rename="${CSS.escape(page.id)}"]`)?.focus(),
                        );
                      }}
                    />
                  ) : (
                    <>
                      <span aria-hidden className={`relative min-w-0 truncate ${page.active || page.home ? "font-semibold" : ""}`}>
                        {page.name}
                      </span>
                      <span aria-hidden className="relative flex shrink-0 items-center">
                        {/* A 16 px glyph in the label, so the CNC drawing reads (UX review 2026-12 P3 31, Proposal). */}
                        <KindChip size={12} glyphSize={ICON_PX} kind={{ icon: page.kindIcon, word, off: page.kindOff }} />
                      </span>
                      {operations && (
                        <OperationsViewToggle pressed={operations.pressed} onPress={() => onToggleOperationsView?.(page.id)} />
                      )}
                      {toolpath && <ToolpathViewToggle pressed={toolpath.pressed} onPress={() => onToggleToolpathView?.(page.id)} />}
                      {labels && viewOnly && page.machine !== null && page.screenWidth >= 96 && (
                        <span className="min-w-0 shrink truncate">{page.machine}</span>
                      )}
                      {controls?.machine && labels && page.machine !== null && (
                        <MachineButton
                          page={page.id}
                          name={page.machine}
                          text={controls.machine.text}
                          profiles={labels.profilesOf(page.kind)}
                          active={page.active}
                          onPick={(profile) => labels.pickMachine(page.id, profile)}
                        />
                      )}
                      {controls?.rename && <RenameButton page={page.id} name={page.name} active={page.active} onPress={() => setRenaming(page.id)} />}
                      {controls?.remove && labels && (
                        <DeleteButton
                          page={page.id}
                          name={page.name}
                          armed={armed}
                          active={page.active}
                          onPress={() =>
                            arm.press(page.id, `Press again to delete ${page.name}`, () =>
                              labels.remove(page.id) ? `${page.name} deleted` : `${page.name} could not be deleted`,
                            )
                          }
                        />
                      )}
                    </>
                  )}
                </span>
              );
            })()}
        </div>
      ))}
      <div role="status" aria-live="polite" className="sr-only">
        {arm.status}
      </div>
      <UserOriginMarks getSession={getSession} />
      <PagePointMarks getSession={getSession} />
      {addPage && (
        <AddPagePlus
          slot={readSlot(slotJson)}
          view={size}
          before={edgeBefore(readSlot(slotJson), pages)}
          source={addPage}
        />
      )}
      {route ? (
        <>
          <RingLabels getSession={getSession} />
          <MaterialMarkers getSession={getSession} />
          <PlayBar
            getSession={getSession}
            frame={{
              left: route.screenX,
              bottom: route.screenY + route.screenHeight,
              width: route.screenWidth,
            }}
          />
        </>
      ) : null}
    </div>
  );
}

/**
 * The Operations view toggle after the Laser chip (`specs/0111-laser-operation-tools`
 * `ux-notes.md` 5): a 20 px `ListTree` button in a 24 px hit area, pressed by default (the
 * pressed look of the "Link corners toggle"), a thin border when unpressed so it still reads as a
 * button over the pasteboard. Per page and session only; no step, no notice.
 */
function OperationsViewToggle({ pressed, onPress }: { pressed: boolean; onPress: () => void }) {
  return <ViewToggle name={OPERATIONS_VIEW_NAME} Glyph={ListTree} pressed={pressed} onPress={onPress} />;
}

/**
 * The Toolpath view toggle after the Operations view toggle (`specs/0029-laser-job-preview-and-output`
 * `ux-notes.md` 3): the same look, `Route`, unpressed by default; pressing it releases the
 * Operations view in the session (the pair is exclusive).
 */
function ToolpathViewToggle({ pressed, onPress }: { pressed: boolean; onPress: () => void }) {
  return <ViewToggle name={TOOLPATH_VIEW_NAME} Glyph={Route} pressed={pressed} onPress={onPress} />;
}

function ViewToggle({
  name,
  Glyph,
  pressed,
  onPress,
}: {
  name: string;
  Glyph: typeof ListTree;
  pressed: boolean;
  onPress: () => void;
}) {
  return (
    <Tooltip side="bottom" content={name}>
      <button
        type="button"
        aria-pressed={pressed}
        aria-label={name}
        onClick={onPress}
        className="pointer-events-auto -my-0.5 flex size-6 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
      >
        <span
          className={`flex size-5 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] ${
            pressed
              ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]"
              : "border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] hover:bg-[var(--editor-accent-hover)]"
          }`}
        >
          <Glyph aria-hidden {...GLYPH} />
        </span>
      </button>
    </Tooltip>
  );
}
