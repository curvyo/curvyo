import { useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Info } from "lucide-react";

import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { CncInfoContext, getCncInfoRequest } from "@/lib/cncInfoRequest";
import {
  CNC_INFO_BUTTONS,
  CNC_INFO_ENTRIES,
  CNC_INFO_INTRO,
  CNC_INFO_PAGE_ID,
  CNC_INFO_TARGETS,
  CNC_INFO_TITLE,
  CNC_MATERIAL_LINES,
  CNC_MATERIALS_TAIL,
  CNC_WINDOW_AFTER,
  CNC_WINDOW_HEAD,
  CNC_WINDOW_TABLES,
  cncInfoEntryId,
  formulaParts,
  infoEntryParts,
} from "@/lib/cncMaterialsText";

/**
 * The (i) buttons and the About CNC materials page (`specs/hhhm-cnc-materials` criterion 21,
 * `ux-notes.md` 10): the customer's deliberate request, "make a good help page". A press opens the
 * page at the entry of its field; Escape on the page returns to the field it came from (see
 * `lib/cncInfoRequest.ts`).
 */

/** Text with "v_c" and "f_z" set as subscripts (the page's text keeps them plain). */
function Formula({ text }: { text: string }) {
  return (
    <>
      {formulaParts(text).map((part, index) =>
        part.sub ? (
          // eslint-disable-next-line react/no-array-index-key
          <sub key={index}>{part.text}</sub>
        ) : (
          <span key={index}>{part.text}</span>
        ),
      )}
    </>
  );
}

/** The two window tables under the Feed per tooth entry (UX 10.2): a caption and three columns. */
function WindowTables() {
  return (
    <>
      {CNC_WINDOW_TABLES.map((table) => (
        <table key={table.caption} className="mt-2 w-full border-collapse text-[11px] tabular-nums">
          <caption className="pb-1 text-left text-[var(--toolbar-icon)]">{table.caption}</caption>
          <thead>
            <tr>
              {CNC_WINDOW_HEAD.map((head) => (
                <th key={head} scope="col" className="border-b border-[var(--panel-border)] py-0.5 text-left font-semibold">
                  {head}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {table.rows.map((row) => (
              <tr key={row[0]}>
                {row.map((cell, column) => (
                  <td key={cell} className="border-b border-[var(--panel-border)] py-0.5 text-left">
                    {column === 0 ? <span className="font-semibold">{cell}</span> : cell}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      ))}
      <p className="mt-2">{CNC_WINDOW_AFTER}</p>
    </>
  );
}

/** The (i) button beside a field (UX 6.1): a plain 28 px button, a Tab stop after its field. */
export function CncInfoButton({ entry, origin }: { entry: keyof typeof CNC_INFO_BUTTONS; origin: string }) {
  const open = useContext(CncInfoContext);
  const name = CNC_INFO_BUTTONS[entry];
  return (
    <Tooltip content={name} side="bottom">
      <button type="button" aria-label={name} aria-controls={CNC_INFO_PAGE_ID} data-info-origin={origin} className={iconButtonClass("plain", 28)} onClick={() => open(entry, origin)}>
        <Info {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}

/**
 * The body of the About CNC materials tab (UX 6.2): the intro and one entry per term, terms
 * semibold, texts muted. Not a live region; a Tab stop only when it scrolls.
 * An (i) press puts the entry's term at the top with the focus on it; Escape returns.
 */
export function CncInfoPage({ onEscape }: { onEscape: () => void }) {
  const ref = useRef<HTMLElement>(null);
  const [scrolls, setScrolls] = useState(false);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return undefined;
    const measure = () => setScrolls(element.scrollHeight > element.clientHeight + 1);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    const entry = getCncInfoRequest()?.entry;
    if (!entry) return;
    const term = ref.current?.querySelector<HTMLElement>(`#${cncInfoEntryId(CNC_INFO_TARGETS[entry] ?? entry)}`);
    term?.scrollIntoView({ block: "start" });
    term?.focus();
  }, []);
  return (
    <section
      ref={ref}
      id={CNC_INFO_PAGE_ID}
      aria-label={CNC_INFO_TITLE}
      tabIndex={scrolls ? 0 : undefined}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onEscape();
        }
      }}
      className="h-full w-[244px] overflow-y-auto text-sm outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
    >
      <p className="text-[var(--toolbar-icon)]">{CNC_INFO_INTRO}</p>
      <dl className="mt-3 flex flex-col gap-3">
        {CNC_INFO_ENTRIES.map((entry) => {
          const { term, text } = infoEntryParts(entry);
          return (
            <div key={term} className="flex flex-col gap-1">
              <dt id={cncInfoEntryId(term)} tabIndex={-1} className="font-semibold text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]">
                {term}
              </dt>
              <dd className="text-[var(--panel-muted-fg)]">
                <Formula text={text} />
                {term === "Feed per tooth" ? <WindowTables /> : null}
                {term === "Materials" ? (
                  <>
                    <ul className="mt-1 list-disc pl-4">
                      {CNC_MATERIAL_LINES.map((line) => (
                        <li key={line}>{line}</li>
                      ))}
                    </ul>
                    <p className="mt-2">{CNC_MATERIALS_TAIL}</p>
                  </>
                ) : null}
              </dd>
            </div>
          );
        })}
      </dl>
    </section>
  );
}
