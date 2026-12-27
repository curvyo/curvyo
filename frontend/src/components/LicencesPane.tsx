// The Licences view (`specs/0160-embroidery` criterion 124, `ux-notes.md` 24.2): the canvas
// area's side pane with one entry per licence, its texts shown as compiled in; it fetches and
// opens nothing.
import { Maximize2, Minimize2, X } from "lucide-react";
import { type KeyboardEvent, useMemo, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { type LicenceEntry, closeLicences, readLicences } from "@/lib/licences";
import type { PaneLayout } from "@/lib/fontPreviewLayout";
import { licences_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** From this pane width the entries are a list column; below, a radiogroup row. */
const WIDE_PX = 560;

function EntryText({ entry }: { entry: LicenceEntry }) {
  return (
    <>
      <h3 className="text-base font-semibold">{entry.name}</h3>
      <p className="mt-2 text-xs">{`Licence ${entry.spdx}`}</p>
      {entry.source ? <p className="text-xs select-text">{`Source ${entry.source}`}</p> : null}
      {entry.commit ? (
        <p className="text-xs">
          Commit <span className="font-mono select-text">{entry.commit}</span>
        </p>
      ) : null}
      {entry.copyright ? <p className="text-xs">{entry.copyright}</p> : null}
      {entry.files.length > 0 ? (
        <>
          <h4 className="mt-3 text-xs font-semibold">Ported files</h4>
          <ul className="font-mono text-xs">
            {entry.files.map((f) => (
              <li key={f} className="overflow-x-auto whitespace-nowrap">
                {f}
              </li>
            ))}
          </ul>
        </>
      ) : null}
      {entry.notice ? (
        <>
          <h4 className="mt-3 text-xs font-semibold">Notice</h4>
          <pre className="max-w-[80ch] font-mono text-xs whitespace-pre-wrap">{entry.notice}</pre>
        </>
      ) : null}
      <h4 className="mt-3 text-xs font-semibold">Licence text</h4>
      <pre className="max-w-[80ch] font-mono text-xs whitespace-pre-wrap">{entry.licenceText}</pre>
    </>
  );
}

export function LicencesPane({
  layout,
  onSwitchView,
  onReturnFocus,
}: {
  layout: PaneLayout;
  onSwitchView: () => void;
  onReturnFocus: () => void;
}) {
  const entries = useMemo(() => readLicences(licences_json()), []);
  const [chosen, setChosen] = useState(0);
  const list = useRef<HTMLDivElement>(null);
  const entry = entries[chosen] ?? entries[0];
  const wide = layout.full || layout.width >= WIDE_PX;
  const FullGlyph = layout.full ? Minimize2 : Maximize2;
  // Escape and Close return the keyboard to the File tab's opener (UX 24.2), else the canvas.
  const close = () => {
    closeLicences();
    const opener = document.querySelector<HTMLElement>("[data-licences-opener]");
    if (opener) opener.focus();
    else onReturnFocus();
  };
  const move = (event: KeyboardEvent) => {
    const last = entries.length - 1;
    const to =
      event.key === "ArrowDown" || event.key === "ArrowRight"
        ? Math.min(last, chosen + 1)
        : event.key === "ArrowUp" || event.key === "ArrowLeft"
          ? Math.max(0, chosen - 1)
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? last
              : null;
    if (to === null) return;
    event.preventDefault();
    setChosen(to);
  };
  return (
    <section
      role="region"
      aria-label="Licences"
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          close();
        }
      }}
    >
      <header className="flex h-7 shrink-0 items-center gap-1 px-2">
        <span className="flex-1 text-[13px] font-semibold">Licences</span>
        {layout.canSplit ? (
          <Tooltip side="left" content={layout.full ? "Split view" : "Full view"}>
            <button
              type="button"
              aria-label={layout.full ? "Split view" : "Full view"}
              className={iconButtonClass()}
              onClick={onSwitchView}
            >
              <FullGlyph size={16} />
            </button>
          </Tooltip>
        ) : null}
        <Tooltip side="left" content="Close">
          <button type="button" aria-label="Close" className={iconButtonClass()} onClick={close}>
            <X {...GLYPH} />
          </button>
        </Tooltip>
      </header>
      <div className={`flex min-h-0 flex-1 ${wide ? "flex-row" : "flex-col"}`}>
        {wide ? (
          <div
            ref={list}
            role="listbox"
            aria-label="Licences"
            tabIndex={0}
            aria-activedescendant={`licence-${chosen}`}
            onKeyDown={move}
            className="w-[216px] shrink-0 overflow-y-auto outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
          >
            {entries.map((e, i) => (
              <div
                key={e.name}
                id={`licence-${i}`}
                role="option"
                aria-selected={i === chosen}
                onClick={() => setChosen(i)}
                className={`flex h-10 cursor-default flex-col justify-center px-2 ${
                  i === chosen ? "bg-[var(--toolbar-icon-active-bg)] text-[var(--toolbar-icon-active-fg)]" : ""
                }`}
              >
                <span className="text-[13px]">{e.name}</span>
                <span className="text-[11px] text-[var(--panel-muted-fg)]">{e.spdx}</span>
              </div>
            ))}
          </div>
        ) : (
          <div role="radiogroup" aria-label="Licences" onKeyDown={move} className="flex shrink-0 gap-1 px-2 py-1">
            {entries.map((e, i) => (
              <button
                key={e.name}
                type="button"
                role="radio"
                aria-checked={i === chosen}
                tabIndex={i === chosen ? 0 : -1}
                onClick={() => setChosen(i)}
                className="h-7 flex-1 rounded-[5px] border border-[var(--field-border)] px-2 text-xs outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] aria-checked:bg-[var(--toolbar-icon-active-bg)] aria-checked:text-[var(--toolbar-icon-active-fg)]"
              >
                {e.name}
              </button>
            ))}
          </div>
        )}
        <div role="document" tabIndex={0} aria-label={entry?.name ?? "Licences"} className="min-h-0 flex-1 overflow-y-auto p-4">
          {entry ? <EntryText entry={entry} /> : null}
        </div>
      </div>
    </section>
  );
}
