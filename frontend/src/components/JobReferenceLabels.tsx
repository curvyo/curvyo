import { useEffect, useState } from "react";

import type { WasmSession } from "@/lib/editorSession";
import { readJobReferenceLabels } from "@/lib/continueMarkers";
import { watchSession } from "@/lib/sessionWatch";

/** The 2px halo around the labels, as the dimension text has it. */
const HALO = "0 0 2px var(--selection-casing), 0 0 2px var(--selection-casing), 0 0 2px var(--selection-casing)";

/**
 * The labels of the Continue job's reference markers, "Reference point" or "Reference 1" and
 * "Reference 2" (`specs/x0k2-continue-job` ux-notes 6). The session places them; this only draws
 * them as host text over the canvas, `aria-hidden`, never hit. The one whose confirm is next is
 * drawn in the accent.
 */
export function JobReferenceLabels({ getSession }: { getSession: () => WasmSession | null }) {
  const [json, setJson] = useState("[]");
  useEffect(() => {
    let previous = "";
    return watchSession(getSession, (session) => {
      const next = session?.job_reference_marker_labels_json() ?? "[]";
      if (next !== previous) {
        previous = next;
        setJson(next);
      }
    });
  }, [getSession]);
  const labels = readJobReferenceLabels(json);
  if (labels.length === 0) return null;
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden" data-job-reference-labels="">
      {labels.map((label) => (
        <span
          key={label.text}
          className="absolute whitespace-nowrap leading-none"
          style={{
            left: label.x,
            top: label.y,
            transform: "translate(0, -100%)",
            color: label.next ? "var(--editor-accent)" : "var(--toolbar-icon)",
            fontSize: "11px",
            textShadow: HALO,
          }}
        >
          {label.text}
        </span>
      ))}
    </div>
  );
}
