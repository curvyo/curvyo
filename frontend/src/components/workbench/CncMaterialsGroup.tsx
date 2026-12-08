import { type KeyboardEvent, useState } from "react";
import { BookmarkPlus, Copy, Plus, Trash2 } from "lucide-react";

import { LibrarySyncToggle } from "@/components/LibrarySyncToggle";
import { CncInfoButton } from "@/components/panel/CncInfo";
import { materialOrigin, originMaterial, useRestoreInfoFocus } from "@/lib/cncInfoRequest";
import { CncRangeEditor } from "@/components/panel/CncRangeEditor";
import { GLYPH, iconButtonClass, SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { armText, ICON, MUTED, RenameField } from "@/components/workbench/cncTabParts";
import type { ManufacturingView, WorkbenchesApi } from "@/hooks/useWorkbenches";
import type { CncMaterial } from "@/lib/cncView";
import type { LibrarySyncApi } from "@/lib/devicesApi";
import { librarySyncOn } from "@/lib/librarySyncView";

/** The Note of an own material (UX 3.2): a wrapping text area, committed on blur, Escape restores. */
function NoteField({ material, api }: { material: CncMaterial; api: WorkbenchesApi["cnc"] }) {
  const [text, setText] = useState(material.note);
  const [message, setMessage] = useState("");
  return (
    <label className="flex flex-col gap-1">
      <span className="text-xs font-semibold text-[var(--toolbar-icon)]">Note</span>
      <textarea
        aria-label="Note"
        aria-invalid={message !== ""}
        maxLength={200}
        rows={2}
        value={text}
        className="w-[228px] resize-none rounded-[5px] border border-[var(--field-border)] bg-[var(--field-bg)] px-2 py-1 text-sm text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
        onChange={(e) => setText(e.target.value)}
        onBlur={() => {
          if (text === material.note) return;
          const result = api.setMaterial(material.id, "note", text);
          setMessage(result);
          if (result !== "") setText(material.note);
        }}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            setText(material.note);
          }
        }}
      />
    </label>
  );
}

/** The two ranges of a material: the range editors of an own material, plain lines on a starter
 * (UX 3.1, 4); the (i) beside each label (D7). */
function Ranges({ material, own, api, onReturnFocus }: { material: CncMaterial; own: boolean; api: WorkbenchesApi["cnc"]; onReturnFocus: () => void }) {
  const [cutting, fz] = [material.cutting, material.fz];
  const info = (entry: "cutting speed" | "feed per tooth") => <CncInfoButton entry={entry} origin={materialOrigin(material.id, entry)} />;
  if (!own) {
    return (
      <>
        <div className="flex flex-col">
          <div className="flex h-7 items-center justify-between">
            <span className="text-xs font-semibold text-[var(--toolbar-icon)]">Cutting speed, m/min</span>
            {info("cutting speed")}
          </div>
          <span className="text-sm tabular-nums text-[var(--toolbar-icon)]">{`${cutting[0]} to ${cutting[1]}`}</span>
        </div>
        <div className="flex flex-col">
          <div className="flex h-7 items-center justify-between">
            <span className="text-xs font-semibold text-[var(--toolbar-icon)]">Feed per tooth, mm</span>
            {info("feed per tooth")}
          </div>
          <span className="text-sm tabular-nums text-[var(--toolbar-icon)]">{`${fz[0]} to ${fz[1]}`}</span>
        </div>
      </>
    );
  }
  const pair = (field: "cutting" | "fz") => (part: "min" | "max" | "pair", text: string) =>
    api.setMaterial(material.id, part === "pair" ? field : `${field}_${part}`, text);
  return (
    <>
      <CncRangeEditor
        id={`${material.id}:cutting`}
        label="Cutting speed"
        unit="m/min"
        names="Cutting speed"
        shown={{ min: String(cutting[0]), max: String(cutting[1]) }}
        info={info("cutting speed")}
        commit={pair("cutting")}
        onReturnFocus={onReturnFocus}
      />
      <CncRangeEditor
        id={`${material.id}:fz`}
        label="Feed per tooth"
        unit="mm"
        names="Feed per tooth"
        shown={{ min: String(fz[0]), max: String(fz[1]) }}
        info={info("feed per tooth")}
        commit={pair("fz")}
        onReturnFocus={onReturnFocus}
      />
    </>
  );
}

/**
 * The Materials group of the Tools and materials tab (`specs/hhhm-cnc-materials` criteria
 * 3 to 5, `ux-notes.md` 1 to 4): the nine starters, the maker's CNC materials by name, "In this
 * project" for a copy the library lacks, damaged and newer rows; an unfolded material shows its two
 * ranges (range editors on an own material), the Note, the source line of a starter and the result
 * line. Same controls as the tools: rename in place (F2, double-click), Duplicate (Ctrl+D), the sync
 * toggle and the armed trash. No hint text.
 */
export function CncMaterialsGroup({
  view,
  workbenches,
  library,
  onReturnFocus,
}: {
  view: ManufacturingView;
  workbenches: WorkbenchesApi;
  library?: LibrarySyncApi;
  onReturnFocus: () => void;
}) {
  const restored = useRestoreInfoFocus();
  const [unfolded, setUnfolded] = useState<string | null>(originMaterial(restored));
  const [armed, setArmed] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const api = workbenches.cnc;
  const materials = view.cnc?.materials ?? [];
  const listed = materials.filter((m) => m.section === "starter" || m.section === "own");
  const project = materials.filter((m) => m.section === "project");
  const rest = materials.filter((m) => m.section === "damaged" || m.section === "newer");
  const row = (material: CncMaterial) => {
    const own = material.section === "own";
    const duplicate = () => {
      const id = api.duplicateMaterial(material.id);
      if (id) {
        setUnfolded(id);
        setRenaming(id);
      }
    };
    const onKeyDown = (e: KeyboardEvent<HTMLLIElement>) => {
      if (e.key === "F2" && own) {
        e.preventDefault();
        setRenaming(material.id);
      }
      if (e.key.toLowerCase() === "d" && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        duplicate();
      }
    };
    return (
      <li key={material.id} className={`flex flex-col gap-1 rounded-[5px] px-1 py-1 ${armed === material.id ? "bg-[var(--destructive-soft)]" : ""}`} onKeyDown={onKeyDown}>
        <div className="flex min-h-10 items-center gap-1 pointer-coarse:min-h-12">
          {renaming === material.id ? (
            <RenameField
              name={material.name}
              label="Material name"
              height={24}
              onDone={(text) => {
                if (text !== null && text.trim() !== "") api.renameMaterial(material.id, text);
                setRenaming(null);
              }}
            />
          ) : (
            <button
              type="button"
              aria-label={`${material.name}, ${material.line2.replace(/(\d)–(\d)/g, "$1 to $2")}`}
              aria-expanded={unfolded === material.id}
              className="flex min-w-0 flex-1 flex-col items-start text-left outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              onClick={() => {
                setArmed(null);
                setUnfolded(unfolded === material.id ? null : material.id);
              }}
              onDoubleClick={() => own && setRenaming(material.id)}
            >
              <span className="max-w-full truncate text-sm text-[var(--toolbar-icon)]">{material.name}</span>
              <span className={`${MUTED} w-full truncate`}>{material.line2}</span>
            </button>
          )}
          <Tooltip side="left" content="Duplicate">
            <button type="button" aria-label={`Duplicate ${material.name}`} className={ICON} onClick={duplicate}>
              <Copy {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
          {own && library ? (
            <LibrarySyncToggle
              name={material.name}
              on={librarySyncOn(library.view, "materials", material.id)}
              view={library.view}
              onToggle={() => library.switch("material", material.id, !librarySyncOn(library.view, "materials", material.id))}
              slot="flex h-6 w-6"
            />
          ) : null}
          {own ? (
            <Tooltip side="left" content={armed === material.id ? armText(material.name) : "Delete"}>
              <button
                type="button"
                aria-label={armed === material.id ? armText(material.name) : `Delete ${material.name}`}
                className={ICON}
                onBlur={() => setArmed(null)}
                onClick={() => {
                  if (armed === material.id) {
                    api.removeMaterial(material.id);
                    setArmed(null);
                  } else setArmed(material.id);
                }}
              >
                <Trash2 {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          ) : material.section === "project" ? (
            <Tooltip side="left" content="Save to library">
              <button type="button" aria-label={`Save ${material.name} to library`} className={ICON} onClick={() => api.saveMaterial(material.id)}>
                <BookmarkPlus {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          ) : null}
        </div>
        {unfolded === material.id && (own || material.section === "starter") ? (
          <div className="flex w-[228px] flex-col gap-2 border-l-2 border-[var(--editor-accent)] pl-3">
            <Ranges material={material} own={own} api={api} onReturnFocus={onReturnFocus} />
            {own ? <NoteField key={material.id + material.note} material={material} api={api} /> : material.note ? <p className="text-xs text-[var(--toolbar-icon)]">{material.note}</p> : null}
            {material.source ? <span className={MUTED}>{material.source}</span> : null}
            {material.result ? <span className={`${MUTED} whitespace-normal tabular-nums`}>{material.result}</span> : null}
          </div>
        ) : null}
      </li>
    );
  };
  return (
    <section aria-label="Materials" className="flex flex-col gap-2">
      <div className="flex h-7 items-center justify-between">
        <h3 className={SECTION_HEADING}>Materials</h3>
        <Tooltip side="left" content="New material">
          <button
            type="button"
            aria-label="New material"
            className={iconButtonClass("plain", 28)}
            onClick={() => {
              const id = api.addMaterial();
              if (id) {
                setUnfolded(id);
                setRenaming(id);
              }
            }}
          >
            <Plus {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
      <ul role="list" className="flex flex-col">
        {listed.map(row)}
      </ul>
      {project.length > 0 ? (
        <>
          <h3 className={SECTION_HEADING}>In this project</h3>
          <ul role="list" className="flex flex-col">
            {project.map(row)}
          </ul>
        </>
      ) : null}
      {rest.map((m) => (
        <div key={m.id} className="flex flex-col px-1">
          <span className="text-sm text-[var(--toolbar-icon)]">{m.name}</span>
          <span className={MUTED}>{m.line2}</span>
        </div>
      ))}
    </section>
  );
}
