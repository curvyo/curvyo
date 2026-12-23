// The Jog tab's "Job references" row group (`specs/x0k2-continue-job` ux-notes 18.1, criterion 27): Set
// reference 1 and 2 for the job Start would start next, with the "Set from here" look of the Points rows.
// The connector takes the head's position itself; the row's coordinates are the answer.
import { Crosshair, LoaderCircle } from "lucide-react";
import { useState } from "react";

import { Cell, PointRowLine } from "@/components/machinePane/PointRow";
import { GLYPHS } from "@/components/machinePane/pointGlyphs";
import { SMALL } from "@/components/workbench/machineStyles";
import type { MachineControlsModel } from "@/hooks/useMachineControls";
import { UNKNOWN_TYPE, referenceCause, referenceCaption, referenceJob, referenceRows } from "@/lib/jobReferences";

const CAPTION = "flex h-6 items-center px-1 text-[11px] text-[var(--panel-muted-fg)]";

export function JobReferences({ model }: { model: MachineControlsModel }) {
  const [pending, setPending] = useState<1 | 2 | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [unsupported, setUnsupported] = useState(false);
  const entry = model.entry;
  const owner = entry.session?.role === "Owner";
  const job = referenceJob(entry);
  // Owner apps only, a job that has not started (a mill's too: its job makes spots, slice 8), and a connector that knows the message (X15).
  if (!owner || unsupported || job === null) return null;
  const press = (index: 1 | 2) => {
    if (pending !== null) return;
    setFailure(null);
    setPending(index);
    void model
      .listPress({ kind: "setReference", jobId: job.job_id, index }, (cause) => {
        if (cause === UNKNOWN_TYPE) setUnsupported(true);
        else setFailure(cause);
      })
      .then(() => {
        setPending(null);
      });
  };
  return (
    <>
      <div role="rowgroup" aria-label="Job references">
        <div role="row" className={CAPTION}>
          <span role="columnheader">{referenceCaption(job)}</span>
        </div>
        {referenceRows(job).map((row) => (
          <PointRowLine
            key={row.index}
            id={`job-reference:${row.index}`}
            lead={<Crosshair {...SMALL} aria-hidden />}
            name={row.name}
            coords={row.coords ?? "not set"}
            moving={false}
            movingText=""
            go={null}
            set={
              <Cell
                label={`Set reference ${row.index} for ${job.name}`}
                cause={referenceCause(entry)}
                onPress={() => {
                  press(row.index);
                }}
                extra={{
                  "data-job-reference": String(row.index),
                  ...(pending === null ? {} : { "aria-busy": "true" }),
                }}
              >
                {pending === row.index ? (
                  <LoaderCircle size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden className="motion-safe:animate-spin" />
                ) : (
                  GLYPHS.set
                )}
              </Cell>
            }
            third={null}
          />
        ))}
      </div>
      {failure === null ? null : (
        <p role="alert" className="px-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]">
          {failure}
        </p>
      )}
    </>
  );
}
