import { Plus } from "lucide-react";
import { useRef, useState } from "react";

import { AddLine, Cell, EyeCell, Trash } from "@/components/machinePane/PointRow";
import { GLYPHS, LEADS } from "@/components/machinePane/pointGlyphs";
import { RenameField } from "@/components/ui/rename-field";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import type { OutputApi } from "@/hooks/useOutput";
import { addDefaults, coordText } from "@/lib/machinePointsView";
import { type PagePointsView, pointStoredWords } from "@/lib/outputView";

/** What the block needs of the paired machine: whether it offers Store position, why it is greyed
 * (the causes of Set origin here) and the head's position in work coordinates. */
export interface HeadSource {
  present: boolean;
  cause: string | null;
  at: [number, number] | null;
}

function coordsLine(x: number, y: number): string {
  return `X ${coordText(x)} Y ${coordText(y)}`;
}

/**
 * The Page points block of the Output group (`specs/0140-laser-positioning` `ux-notes.md` LP12 to
 * LP16): the heading with Store position and Add point, the fixed User origin row, and one two-line
 * row per point with the eye, Set here and the armed trash. The page's points are in the job
 * file's work coordinates (`adrs.md` P3); the rules are Rust's, this draws and sends the presses.
 */
export function PagePointsBlock({ view, api, head }: { view: PagePointsView; api: OutputApi; head: HeadSource }) {
  const arm = useDeleteArm();
  const [adding, setAdding] = useState(false);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [said, setSaid] = useState("");
  // The add line closes onto Add point, so the keyboard keeps its place (LP12).
  const addButton = useRef<HTMLSpanElement>(null);
  const closeAdd = () => {
    setAdding(false);
    addButton.current?.querySelector("button")?.focus();
  };
  const count = view.points.length;
  const at = head.at;
  const storeCause = view.full ? "100 points at most" : head.cause;
  const store = () => {
    if (storeCause !== null || at === null) return;
    if (api.storePagePoint(at[0], at[1])) setSaid(pointStoredWords(`Point ${count + 1}`));
  };
  const setHere = (cause: string | null, press: (x: number, y: number) => void) => {
    if (cause === null && at !== null) press(at[0], at[1]);
  };
  const heading = `${count === 0 ? "" : `${count} · `}work coordinates`;
  return (
    <section aria-label="Page points" data-page-points className="flex flex-col gap-1">
      <div className="flex h-7 items-center gap-1.5">
        <h4 className="text-xs font-semibold text-[var(--toolbar-icon)]">Page points</h4>
        <span className="text-[11px] text-[var(--panel-muted-fg)]">{heading}</span>
        <span className="flex-1" />
        {head.present ? (
          <Cell label="Store position" cause={storeCause} onPress={store}>
            {GLYPHS.set}
          </Cell>
        ) : null}
        <span ref={addButton} className="flex">
          <Cell
            label="Add point"
            cause={adding ? "Adding a point" : view.full ? "100 points at most" : null}
            onPress={() => setAdding(true)}
          >
            <Plus size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
          </Cell>
        </span>
      </div>
      <p role="status" className="sr-only">
        {arm.status !== "" ? arm.status : said}
      </p>
      {view.userOrigin === null ? null : (
        <div data-page-point-row="user-origin" className="flex min-h-11 items-center gap-1.5 rounded-[5px] px-1">
          <span className="flex size-5 shrink-0 items-center justify-center text-[var(--toolbar-icon)]">{GLYPHS.set}</span>
          <span className="min-w-0 flex-1">
            <span className="block truncate text-sm text-[var(--toolbar-icon)]">User origin</span>
            <span className="block text-xs tabular-nums text-[var(--panel-muted-fg)]">{coordsLine(view.userOrigin[0], view.userOrigin[1])}</span>
          </span>
          {head.present ? (
            <Cell label="Set origin here" cause={head.cause} onPress={() => setHere(head.cause, (x, y) => api.setUserOrigin(x, y))}>
              {GLYPHS.set}
            </Cell>
          ) : null}
        </div>
      )}
      {view.points.map((point, index) => {
        const id = `page:${index}`;
        const armed = arm.armed === id;
        return (
          <div
            key={id}
            data-page-point-row={index}
            className={`flex min-h-11 items-center gap-1.5 rounded-[5px] px-1 ${armed ? "bg-[var(--destructive-soft)]" : ""}`}
          >
            <span className="flex size-5 shrink-0 items-center justify-center text-[var(--toolbar-icon)]">{LEADS.own}</span>
            <span className="min-w-0 flex-1">
              {renaming === index ? (
                <RenameField
                  autoFocus
                  aria-label={`Rename ${point.name}`}
                  defaultValue={point.name}
                  maxLength={64}
                  className="w-full"
                  onFocus={(event) => event.currentTarget.select()}
                  onKeyDown={(event) => {
                    if (event.key === "Escape") setRenaming(null);
                    if (event.key === "Enter" && api.renamePagePoint(index, event.currentTarget.value) === "") setRenaming(null);
                  }}
                  onBlur={(event) => {
                    if (api.renamePagePoint(index, event.currentTarget.value) === "" || event.currentTarget.value.trim() === "") setRenaming(null);
                  }}
                />
              ) : (
                <span
                  className="block truncate text-sm text-[var(--toolbar-icon)]"
                  tabIndex={0}
                  onDoubleClick={() => setRenaming(index)}
                  onKeyDown={(event) => event.key === "F2" && setRenaming(index)}
                >
                  {point.name}
                </span>
              )}
              <span className="block text-xs tabular-nums text-[var(--panel-muted-fg)]">{coordsLine(point.x, point.y)}</span>
            </span>
            <span className="flex w-6 shrink-0 justify-center">
              <EyeCell name={point.name} shown={point.shown} onToggle={(on) => api.setPagePointShown(index, on)} />
            </span>
            {head.present ? (
              <span className="flex w-6 shrink-0 justify-center">
                <Cell label={`Set ${point.name} here`} cause={head.cause} onPress={() => setHere(head.cause, (x, y) => api.setPagePointHere(index, x, y))}>
                  {GLYPHS.set}
                </Cell>
              </span>
            ) : null}
            <span className="flex w-6 shrink-0 justify-center">
              <Trash
                id={id}
                name={point.name}
                armed={armed}
                onPress={() =>
                  arm.press(id, `Press again to delete ${point.name}`, () => {
                    api.deletePagePoint(index);
                    return `${point.name} deleted`;
                  })
                }
              />
            </span>
          </div>
        );
      })}
      {adding ? (
        <AddLine
          start={addDefaults(count, at === null ? null : [at[0], at[1], 0])}
          z={false}
          twoLine
          onKeep={(point) => {
            const error = api.addPagePoint(point.name, point.x, point.y);
            if (error === "") closeAdd();
            return error === "" ? null : error;
          }}
          onCancel={closeAdd}
        />
      ) : null}
    </section>
  );
}
