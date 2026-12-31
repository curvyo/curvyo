import { MapPin } from "lucide-react";
import { useRef } from "react";

import { OutputPick } from "@/components/panel/OutputPick";
import type { OutputApi } from "@/hooks/useOutput";
import type { StartPointView } from "@/lib/outputView";

/** What the pick reads while the linked point is gone (`specs/0140-laser-positioning` LP20). */
export const POINT_MISSING = "Point missing";

/**
 * The point pick under Start while Stored point is picked (LP19, LP20): the profile's points, then
 * the page's, each with its list as a note. A gone point reads "Point missing" and blocks the job
 * (the check names it); a profile point without a reported work offset says so on a muted line.
 */
export function StartPointPick({
  view,
  api,
  openRequest,
  onReturnFocus,
}: {
  view: StartPointView;
  api: OutputApi;
  /** Counts up to open the pick from outside: the check "Start point is missing" (LP20). */
  openRequest: number;
  onReturnFocus: () => void;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const options = view.options.map((option, index) => ({
    id: String(index),
    name: option.name,
    pickable: true,
    note: option.note,
  }));
  const picked = view.selected === null ? null : view.options[view.selected];
  return (
    <>
      <OutputPick
        label="Point"
        Icon={MapPin}
        value={view.selected === null ? "" : String(view.selected)}
        valueText={picked === null || picked === undefined ? POINT_MISSING : picked.name}
        options={options}
        buttonRef={button}
        openRequest={openRequest}
        onPick={(id) => api.setStartPoint(Number(id))}
        onReturnFocus={onReturnFocus}
        dataName="data-start-point-pick"
      />
      {view.notice === null ? null : <p className="px-1.5 text-[11px] text-[var(--panel-muted-fg)]">{view.notice}</p>}
    </>
  );
}
