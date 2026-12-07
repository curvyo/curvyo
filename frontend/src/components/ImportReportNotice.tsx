// The report after a LightBurn import (`specs/0179-lbrn2-import` `ux-notes.md` section 3, L2): the
// lines of what was skipped or changed, and OK. No timer, no focus move.
import { Check } from "lucide-react";

import { Button } from "@/components/ui/button";
import { setImportReport, useImportReport } from "@/lib/importReport";

export function ImportReportNotice() {
  const report = useImportReport();
  if (!report) {
    return null;
  }
  return (
    <div role="status" aria-live="polite" className="import-report-notice">
      <span className="whitespace-pre-line">{report}</span>
      <Button icon={Check} size="bar" className="h-7" onClick={() => setImportReport(null)}>
        OK
      </Button>
    </div>
  );
}
