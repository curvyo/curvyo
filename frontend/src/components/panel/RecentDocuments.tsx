import { FileText, X } from "lucide-react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, TEXT_LINK_CLASS } from "@/components/ui/looks";
import type { RecentDocumentsApi } from "@/hooks/useRecentDocuments";
import {
  opensRecentDocument,
  recentDocumentLabel,
  recentDocumentLine,
  removeRecentLabel,
} from "@/lib/recentDocuments";

const ICON =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:size-9";

/**
 * The File tab's Recent section (`specs/39n4-recent-documents` criteria 9 to 13, `ux-notes.md`):
 * up to ten documents, most recent first, each a file name over its folder, with Remove and a
 * Clear list link. It looks like the recent workspaces rows. Desktop only; hidden while empty.
 */
export function RecentDocuments({ recent, onReturnFocus }: { recent: RecentDocumentsApi; onReturnFocus: () => void }) {
  if (recent.rows.length === 0) {
    return null;
  }
  return (
    <section aria-label="Recent documents" className="mt-3 flex flex-col">
      <div className="flex min-h-7 items-center gap-1">
        <p className="flex-1 text-sm font-semibold text-[var(--toolbar-icon)]">Recent</p>
        <button
          type="button"
          className={`${TEXT_LINK_CLASS} text-xs`}
          onClick={(event) => {
            recent.clear();
            if (event.detail > 0) {
              onReturnFocus();
            }
          }}
        >
          Clear list
        </button>
      </div>
      <ul className="flex flex-col">
        {recent.rows.map((row, index) => (
          <li key={row.path} className="flex h-10 items-center gap-1 pointer-coarse:h-11">
            <Tooltip side="left" content={row.path}>
              <button
                type="button"
                aria-label={recentDocumentLabel(row)}
                onClick={(event) => {
                  if (!opensRecentDocument(row)) {
                    event.currentTarget.parentElement?.querySelector<HTMLElement>("[data-recent-remove]")?.focus();
                    return;
                  }
                  recent.open(index);
                  if (event.detail > 0) {
                    onReturnFocus();
                  }
                }}
                className="flex h-full min-w-0 flex-1 items-center gap-2 rounded-[5px] px-1 text-left outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                style={{ opacity: row.found ? 1 : 0.55 }}
              >
                <span aria-hidden className="flex text-[var(--toolbar-icon)]">
                  <FileText {...GLYPH} />
                </span>
                <span className="flex min-w-0 flex-col">
                  <span className="truncate text-sm text-[var(--toolbar-icon)]">{row.name}</span>
                  <span className="truncate text-xs text-[var(--panel-muted-fg)]" style={{ direction: "rtl", textAlign: "left" }}>
                    {recentDocumentLine(row)}
                  </span>
                </span>
              </button>
            </Tooltip>
            <Tooltip side="left" content={removeRecentLabel(row)}>
              <button
                type="button"
                data-recent-remove=""
                aria-label={removeRecentLabel(row)}
                onClick={() => recent.remove(index)}
                className={ICON}
              >
                <X {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          </li>
        ))}
      </ul>
    </section>
  );
}
