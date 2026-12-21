import { Import } from "lucide-react";
import { useEffect, useId, useRef, useSyncExternalStore } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { GLYPH, ICON_BUTTON } from "@/components/workbench/machineStyles";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import type { WorkbenchesApi } from "@/hooks/useWorkbenches";
import { type DifferencesBlock, decodeBlock, differenceAnnouncer, settingsJson } from "@/lib/machineDifferences";
import { isTauri } from "@/platform/host";

interface ViewProps {
  /** The block, `null` while the controller reports no settings (no place at all). */
  block: DifferencesBlock | null;
  /** The press of Take from machine; whether it changed anything. */
  onTake: () => boolean;
  /** Where focus goes after the press and when the block leaves under the focus. */
  onFocusTarget: () => void;
}

/**
 * The block "Differs from machine" (`specs/cac8` UX notes section 2): the 28 px title line with the
 * symbol button Take from machine, and one row per field. While the controller reports settings
 * the title line's place stays, empty, so nothing slides under the pointer after the press;
 * without reported settings there is no place. Rows are no controls: one button takes them all.
 */
export function MachineDifferencesView({ block, onTake, onFocusTarget }: ViewProps) {
  const titleId = useId();
  const focused = useRef(false);
  const had = useRef(false);
  const shown = block !== null && block.rows.length > 0;
  useEffect(() => {
    if (had.current && !shown && focused.current) {
      focused.current = false;
      onFocusTarget();
    }
    had.current = shown;
  }, [shown, onFocusTarget]);
  if (block === null) return null;
  if (!shown) return <div aria-hidden data-machine-differences="" className="h-7 shrink-0" />;
  return (
    <div role="group" aria-labelledby={titleId} data-machine-differences="" className="flex flex-col">
      <div className="flex h-7 items-center justify-between gap-2">
        <span id={titleId} className="text-xs text-[var(--panel-muted-fg)]">
          Differs from machine
        </span>
        <Tooltip side="left" content="Take from machine">
          <button
            type="button"
            aria-label="Take from machine"
            aria-describedby={titleId}
            className={ICON_BUTTON}
            onFocus={() => {
              focused.current = true;
            }}
            onBlur={() => {
              focused.current = false;
            }}
            onClick={() => {
              if (onTake()) onFocusTarget();
            }}
          >
            <Import {...GLYPH} />
          </button>
        </Tooltip>
      </div>
      <dl className="m-0 flex flex-col">
        {block.rows.map((row) => (
          <div key={row.key} className="flex min-h-5 flex-wrap items-baseline justify-between gap-x-2 text-xs">
            <dt className="text-[var(--panel-muted-fg)]">{row.name}</dt>
            <dd className="m-0 ml-auto text-right tabular-nums text-[var(--toolbar-icon)]">
              <span aria-hidden className="whitespace-nowrap">
                {row.text}
              </span>
              <span className="sr-only">{row.spoken}</span>
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

interface Props {
  /** The machine record the block is about; empty for the active page's machine. */
  machineId: string;
  /** The record whose connector the controller's settings come from, and its address. */
  profileId: string | null;
  address: string;
  /** Where the block stands: the live line is kept per place, so each place tells a return. */
  place: "page" | "settings";
  workbenches: WorkbenchesApi;
  /** Focus after a press: the profile button on the page, Read in the Settings tab. */
  onFocusTarget: () => void;
}

/**
 * The one component of the block, in the page's Machine group and in the Settings tab of the
 * Machine pane: it reads the controller's settings from the connector link (`Welcome`, pushed
 * after every read and write), asks the session for the rows on every render, and takes on a
 * press. Absent in the browser build and for a controller that sends no settings.
 */
export function MachineDifferences({ machineId, profileId, address, place, workbenches, onFocusTarget }: Props) {
  const live = isTauri && profileId !== null && address !== "";
  // Bootstrapping: on the Document tab alone nothing else reads the pairing and a status.
  const entry = useLinkEntry(profileId, address, live, true);
  const settings = live ? settingsJson(entry.controller?.settings) : "null";
  const machines = workbenches.machines;
  const block = settings === "null" ? null : decodeBlock(machines.differences(machineId, settings));
  const key = `${profileId ?? ""}/${place}`;
  const names = block === null ? [] : block.rows.map((row) => row.name);
  const joined = names.join("\u0000");
  useEffect(() => {
    differenceAnnouncer.report(key, joined === "" ? [] : joined.split("\u0000"));
  }, [key, joined]);
  return (
    <MachineDifferencesView
      block={block}
      onTake={() => machines.takeFromMachine(machineId, settings)}
      onFocusTarget={onFocusTarget}
    />
  );
}

/** The one polite status of the app for a changed set of differences (UX 8); it renders nothing visible. */
export function DifferenceStatus() {
  const text = useSyncExternalStore(differenceAnnouncer.subscribe, differenceAnnouncer.get, differenceAnnouncer.get);
  return (
    <div role="status" className="sr-only">
      {text}
    </div>
  );
}
