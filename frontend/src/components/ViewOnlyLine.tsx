import { useEffect, useState } from "react";

import { VIEW_ONLY_REFUSAL, VIEW_ONLY_REFUSAL_MS, viewOnlyLine } from "@/lib/viewOnly";
import { usePreviewState } from "@/lib/historyPreviewStore";
import { useViewOnly, useViewOnlyRefusals } from "@/lib/viewOnlyStore";

/**
 * The persistent line of the canvas notice slot while the document is view only (ADR dqvc
 * decision 3, UX notes §2): the Document preview banner without its frame and button. A Document
 * preview takes the slot while it lasts; a key that would edit or save adds the refusal chip.
 */
export function ViewOnlyLine({ shared = false }: { shared?: boolean }) {
  const notice = useViewOnly();
  const preview = usePreviewState();
  const refusals = useViewOnlyRefusals();
  const [shownFor, setShownFor] = useState(0);
  useEffect(() => {
    if (refusals === 0) {
      return undefined;
    }
    setShownFor(refusals);
    const timer = window.setTimeout(() => setShownFor(0), VIEW_ONLY_REFUSAL_MS);
    return () => window.clearTimeout(timer);
  }, [refusals]);
  if (notice === null) {
    return null;
  }
  const box = {
    background: "var(--toolbar-bg)",
    color: "var(--toolbar-icon)",
    boxShadow: "var(--panel-elevation-shadow)",
  };
  return (
    <>
      {preview.kind === "document" ? null : (
        <div role="status" aria-live="polite" data-view-only="" className="rounded-[8px] p-2 text-xs" style={box}>
          {viewOnlyLine(notice, shared)}
        </div>
      )}
      {shownFor !== 0 ? (
        <div role="alert" data-view-only-refusal="" className="rounded-[8px] p-2 text-xs" style={box}>
          {VIEW_ONLY_REFUSAL}
        </div>
      ) : null}
    </>
  );
}
