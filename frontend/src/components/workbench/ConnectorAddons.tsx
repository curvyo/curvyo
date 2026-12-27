import { TriangleAlert } from "lucide-react";
import { type AddonsSlot, causeText, endFailedText, kindText } from "@/lib/addonsView";

const PLAIN_LINE = "flex h-5 items-baseline justify-between gap-2 text-xs";
const MUTED = "text-xs text-[var(--panel-muted-fg)]";
const SMALL = { size: 12, strokeWidth: 2 } as const;

/**
 * The add-ons the connector announced, read-only (`specs/qg91-machine-heads` criteria 43, 44, 54;
 * `ux-notes.md` 14.5): one line per add-on with its kind or the cause it cannot run, the job-end
 * failure under it, and "Update the connector for add-ons" for an older connector while this
 * machine drives its Air pump by a hook. No control enables, configures or installs a hook.
 */
export function ConnectorAddons({ addons, usesHook }: { addons: AddonsSlot; usesHook: boolean }) {
  const { list, unsupported, endFailed } = addons;
  if (unsupported) {
    return usesHook ? <p className={MUTED}>Update the connector for add-ons</p> : null;
  }
  if (list === null || list.length === 0) return null;
  return (
    <div aria-label="Add-ons" className="flex flex-col">
      <p className={`flex h-5 items-center ${MUTED}`}>Add-ons</p>
      {list.map((addon) => (
        <div key={addon.id} className="flex flex-col">
          <p className={PLAIN_LINE}>
            <span>{addon.id}</span>
            {addon.usable ? (
              <span className="text-[var(--panel-muted-fg)]">{kindText(addon)}</span>
            ) : (
              <span className="flex items-center gap-1">
                <TriangleAlert {...SMALL} aria-hidden />
                {causeText(addon.cause ?? "")}
              </span>
            )}
          </p>
          {endFailed?.id === addon.id ? (
            <p className="flex items-center gap-1 text-xs">
              <TriangleAlert {...SMALL} aria-hidden />
              {endFailedText(addon.id, addons.list)}
            </p>
          ) : null}
        </div>
      ))}
    </div>
  );
}
