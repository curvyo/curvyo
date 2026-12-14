// The live regions of the tool-change guide (`specs/3q0n-machine-setup-and-jog` slice 7,
// `ux-notes.md` 11.8, D36): one polite and one alert region, sr-only, fed by the guide's view. The
// guide itself has none. Mounted beside the guide in the Operations tab, where the status is.
import { useEffect, useMemo, useRef, useState } from "react";

import { type GuideView } from "@/lib/connectorText";
import { type RowText, announce, guideRows } from "@/lib/toolChange";
import { cnc_tool_change_failure_json, cnc_tool_change_strings_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

function table(): RowText[] {
  try {
    return JSON.parse(cnc_tool_change_strings_json()) as RowText[];
  } catch {
    return [];
  }
}

function firstLine(view: GuideView): string | null {
  if (!view.failure) return null;
  try {
    const lines = JSON.parse(cnc_tool_change_failure_json(JSON.stringify(view.failure))) as string[];
    return lines.length > 0 ? lines.join(" ") : null;
  } catch {
    return null;
  }
}

export function ToolChangeAnnouncer({ view, owner }: { view: GuideView | null; owner: boolean }) {
  const strings = useMemo(() => table(), []);
  const before = useRef<GuideView | null>(null);
  const [said, setSaid] = useState<{ polite: string; alert: string }>({ polite: "", alert: "" });
  useEffect(() => {
    const words = announce(before.current, view, (v) => guideRows(v, strings, owner), firstLine);
    before.current = view;
    if (words.polite !== null || words.alert !== null) {
      setSaid((s) => ({ polite: words.polite ?? s.polite, alert: words.alert ?? s.alert }));
    }
  }, [view, owner, strings]);
  return (
    <>
      <p role="status" className="sr-only" data-tool-change-polite>
        {said.polite}
      </p>
      <p role="alert" className="sr-only" data-tool-change-alert>
        {said.alert}
      </p>
    </>
  );
}
