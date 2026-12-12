import { createElement } from "react";
import { ChevronDown, ChevronRight, TriangleAlert } from "lucide-react";

import { SafetyBlock } from "@/components/panel/SafetyChecklist";
import { SECTION_HEADING, SMALL_GLYPH } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import { type SafetyNotice, safetyRowKey } from "@/lib/safetyNotices";
import { glyphOf } from "@/workbenches/iconNames";

/**
 * The end of the Machines tab (`specs/bjx3-safety-notices` ux-notes 5): one block per family with
 * a checklist. A disclosure unfolds the text read-only; the "Show before starting" switch is on
 * while the checklist shows, and turning it off hides it for the current text, as the tick of the
 * checklist does. No machine and no connector are needed; nothing is announced after a change.
 */
export function SafetyNoticesView({
  notices,
  shows,
  open,
  wordOf,
  iconOf,
  onToggle,
  onSwitch,
  onReturnFocus,
}: {
  notices: SafetyNotice[];
  shows: (family: string) => boolean;
  open: ReadonlySet<string>;
  /** The family's word in the list (a family word) and its kind glyph name, from the tab's data. */
  wordOf: (family: string) => string;
  iconOf: (family: string) => string | undefined;
  onToggle: (family: string, open: boolean) => void;
  onSwitch: (notice: SafetyNotice, on: boolean) => void;
  onReturnFocus: () => void;
}) {
  if (notices.length === 0) return null;
  return (
    <section aria-label="Safety notices" className="mt-4 flex flex-col gap-1">
      <h3 className={SECTION_HEADING}>Safety notices</h3>
      {notices.map((notice) => {
        const isOpen = open.has(safetyRowKey(notice.family));
        const bodyId = `safety-notice-${notice.family}`;
        const icon = iconOf(notice.family);
        return (
          <div key={notice.family} className="flex flex-col gap-1">
            <div className="flex min-h-7 items-center gap-1 px-1 pointer-coarse:min-h-9">
              <button
                type="button"
                aria-expanded={isOpen}
                aria-controls={bodyId}
                aria-label={`${notice.heading} notice`}
                className="flex h-7 w-6 shrink-0 items-center justify-center rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
                onClick={() => onToggle(notice.family, !isOpen)}
              >
                {isOpen ? <ChevronDown {...SMALL_GLYPH} aria-hidden /> : <ChevronRight {...SMALL_GLYPH} aria-hidden />}
              </button>
              {icon ? createElement(glyphOf(icon), { ...SMALL_GLYPH, className: "shrink-0 text-[var(--panel-muted-fg)]", "aria-hidden": true }) : null}
              <span className="text-sm text-[var(--toolbar-icon)]">{wordOf(notice.family)}</span>
            </div>
            <ToggleButton
              icon={TriangleAlert}
              label="Show before starting"
              name={`Show ${notice.heading.replace(/^[A-Z][a-z]+/, (word) => word.toLowerCase())} notice before starting`}
              pressed={shows(notice.family)}
              onPressedChange={(on) => onSwitch(notice, on)}
              onReturnFocus={onReturnFocus}
            />
            {isOpen ? (
              <div id={bodyId}>
                <SafetyBlock notice={notice} />
              </div>
            ) : null}
          </div>
        );
      })}
    </section>
  );
}
