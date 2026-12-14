import { useContext, useId, useState } from "react";
import { Check } from "lucide-react";

import { FieldNoticeContext } from "@/components/workbench/fieldNotice";
import { ICON_BUTTON } from "@/components/workbench/rowKeys";
import { FIELD_FRAME } from "@/components/ui/looks";
import { GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import type { FixturesApi } from "@/hooks/useFixtures";
import { noticeUnder } from "@/lib/fixtureSets";
import type { FixtureRow } from "@/lib/fixturesView";

/** The most a height may be, as the session's range says (`specs/3q0n` S15-C1). */
const MAX_MM = 500;

/**
 * The Height of a fixture on a CNC page (`specs/3q0n` S15-C1, S15-C2, `ux-notes.md` 17.1): above
 * the stock's top, in millimetres. A default shows in the derived look with the word "default"
 * and a Use button, and counts as unknown for every check until it is typed or used; a fixture
 * with none shows "Not set". A locked fixture shows the value as text.
 */
export function FixtureHeightField({ row, api, locked }: { row: FixtureRow; api: FixturesApi; locked: boolean }) {
  const height = row.height;
  const id = useId();
  const notices = useContext(FieldNoticeContext);
  const notice = noticeUnder(notices?.notice ?? null, id);
  const [draft, setDraft] = useState<string | null>(null);
  if (height === null) return null;
  const isDefault = height.origin === "default";
  const shown = height.mm === null ? "" : String(Number(height.mm.toFixed(1)));
  const word = isDefault ? "default" : "above stock";
  if (locked) {
    return (
      <div className="flex h-7 items-center gap-1 px-2 text-sm">
        <span className="text-xs text-[var(--panel-muted-fg)]">Height</span>
        <span className="ml-auto tabular-nums text-[var(--toolbar-icon)]">{height.mm === null ? "Not set" : `${shown} mm`}</span>
        <span className="text-[11px] text-[var(--panel-muted-fg)]">{height.mm === null ? "" : word}</span>
      </div>
    );
  }
  const commit = () => {
    if (draft === null) return;
    const number = Number(draft.replace(",", "."));
    setDraft(null);
    if (draft.trim() === "" || !Number.isFinite(number)) return;
    if (number === height.mm && height.origin === "typed") return;
    notices?.claim(id);
    api.setHeight(row.id, number);
  };
  return (
    <div className="flex min-w-0 flex-col gap-1">
      <div className="flex min-w-0 items-center gap-1">
        <label className={`${FIELD_FRAME} min-w-0 flex-1`}>
          <span className="shrink-0 text-xs text-[var(--panel-muted-fg)]">Height</span>
          <input
            aria-label="Height above the stock's top, millimetres"
            aria-description={row.name}
            inputMode="decimal"
            placeholder="Not set"
            max={MAX_MM}
            value={draft ?? shown}
            onChange={(event) => setDraft(event.target.value)}
            onBlur={commit}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                commit();
              } else if (event.key === "Escape") {
                event.preventDefault();
                setDraft(null);
              }
            }}
            className={`min-w-0 flex-1 bg-transparent text-right tabular-nums outline-none placeholder:text-[var(--field-placeholder)] ${isDefault && draft === null ? "text-[var(--field-derived-fg)]" : ""}`}
          />
          <span aria-hidden className="shrink-0 text-xs text-[var(--panel-muted-fg)]">
            mm
          </span>
        </label>
        {height.mm === null ? null : <span className="shrink-0 text-[11px] text-[var(--panel-muted-fg)]">{word}</span>}
        {isDefault && height.mm !== null ? (
          <Tooltip side="left" content="Use">
            <button
              type="button"
              aria-label={`Use ${shown} mm as the height`}
              className={`${ICON_BUTTON} text-[var(--panel-muted-fg)]`}
              onClick={() => api.useHeight(row.id)}
            >
              <Check {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
      {notice ? (
        <p role="status" className="w-0 min-w-full text-xs text-[var(--toolbar-icon)]">
          {notice}
        </p>
      ) : null}
    </div>
  );
}
