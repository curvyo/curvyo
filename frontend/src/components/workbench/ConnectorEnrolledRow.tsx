/**
 * The row of an enrolled connector in the Machines tab's Connectors section (`specs/yccg-cloud`
 * ux-notes 22.4, 22.9 to 22.11).
 */
import { LoaderCircle, RotateCcwKey, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { GLYPH, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { ARMED, BUTTON, OUTLINE } from "@/components/panel/devicesUi";
import { type AddressConnector, placeOf, useFreshEntry } from "@/components/workbench/ConnectorAddressRow";
import { type ConnectorActs, ConnectorMachines } from "@/components/workbench/ConnectorMachines";
import { ConnectorShell } from "@/components/workbench/ConnectorShell";
import { ForgetPairingRow } from "@/components/workbench/ForgetPairingRow";
import { machinesLine } from "@/components/workbench/connectorRows";
import { useArm } from "@/hooks/useArm";
import { type ConnectorRow, acceptLogHeads } from "@/lib/cloudConnectors";
import { enrolledList } from "@/lib/connectorListRows";
import type { LogWarning } from "@/lib/connectorLogHeads";
import { rotateCauseKey } from "@/lib/connectorRotate";
import { rowStateKey } from "@/lib/connectorRowState";
import type { ProfileFacts } from "@/lib/connectorViews";
import { isTauri } from "@/platform/host";
import { connector_cloud_text, connector_cloud_word, connector_log_seen_at, connector_machine_state, connector_version_ok } from "@/wasm-bindings/curvyo_editor_wasm.js";

const ICON = iconButtonClass("plain", 28);
const W = connector_cloud_word;
const T = (key: string, a = "", b = "", c = "") => connector_cloud_text(key, a, b, c);

/** The row's line 2 (ux-notes 22.4's table): its words and whether it is the failure look. */
function rowLine(row: ConnectorRow, path: "cloud" | "lan"): { text: string; failure: boolean } {
  const key = rowStateKey(row.state, row.version, connector_version_ok, row.status?.name ?? null);
  if (key === null && row.machines !== null && row.machines.length !== 1) {
    return machinesLine(path === "cloud" ? W("path-cloud") : W("path-lan"), row.machines);
  }
  if (key === null) {
    const machine = connector_machine_state(row.status?.name ?? "Idle", row.status?.percent ?? -1);
    return { text: T("reachable-line", path, machine), failure: false };
  }
  return { text: W(key), failure: row.state === "notVerified" };
}

/** The log warning (ux-notes 22.10, criterion 81): a Notice-look block above Rotate credentials,
 * an alert once, with OK, which stores the connector's heads now. */
function LogWarningBlock({ row, warning, onOk }: { row: ConnectorRow; warning: LogWarning; onOk: () => void }) {
  const seenAt = connector_log_seen_at(warning.seenAt, -new Date(warning.seenAt * 1000).getTimezoneOffset());
  return (
    <dd className="col-span-2 flex flex-col items-start gap-1 rounded-[6px] border border-[var(--panel-border)] p-2" style={{ background: "var(--toolbar-bg)" }}>
      <p role="alert" className="text-xs">
        {T("log-changed", row.label, warning.which, seenAt)}
      </p>
      <button
        type="button"
        className="h-7 rounded-[6px] border border-[var(--panel-border)] px-2 text-xs"
        onClick={() => {
          acceptLogHeads(row.room);
          onOk();
        }}
      >
        {W("log-ok")}
      </button>
    </dd>
  );
}

/** Rotate credentials, the last row of an owner's body (ux-notes 22.9): armed and destructive;
 * allowed while a job runs, greyed while no channel can carry it or in another tab. Its outcome
 * stays under it until this app session ends. */
function RotateRow({ row, otherTab, onRotate }: { row: ConnectorRow; otherTab: string; onRotate: () => Promise<void> }) {
  const arm = useArm(`rotate-${row.room}`);
  const [busy, setBusy] = useState(false);
  const stateCause = rotateCauseKey(row.state);
  const cause = otherTab !== "" ? otherTab : stateCause === null ? "" : W(stateCause);
  const name = arm.armed ? W("rotate-armed") : W("rotate");
  const outcome = row.rotated;
  return (
    <dd className="col-span-2 flex flex-col gap-1">
      <span {...arm.zone} className="flex">
        <Tooltip content={cause === "" ? name : `${name}\n${cause}`} side="bottom">
          <button
            {...arm.control}
            type="button"
            aria-label={name}
            aria-description={cause === "" ? undefined : cause}
            aria-disabled={cause !== "" || busy}
            aria-busy={busy || undefined}
            className={`${BUTTON} ${arm.armed ? ARMED : OUTLINE} w-[228px]`}
            onClick={() => {
              if (cause !== "" || busy) return;
              arm.press(() => {
                setBusy(true);
                void onRotate().finally(() => setBusy(false));
                return "";
              });
            }}
          >
            {busy ? <LoaderCircle {...GLYPH} aria-hidden className="animate-spin" /> : <RotateCcwKey {...GLYPH} aria-hidden />}
            {W("rotate")}
          </button>
        </Tooltip>
      </span>
      {outcome !== null && "unpaired" in outcome && outcome.unpaired.length > 0 ? (
        <p className="text-xs">{T("must-pair-again", outcome.unpaired.join("\n"))}</p>
      ) : null}
      {outcome !== null && "cause" in outcome ? (
        <p role="alert" className="text-xs text-[var(--destructive)]">
          {T("could-not-rotate", outcome.cause)}
        </p>
      ) : null}
    </dd>
  );
}

/** One enrolled connector (ux-notes 22.4): its state line, its machines, whose it is, and what an
 * owner may do. */
export function ConnectorEnrolledRow({
  row,
  open,
  onToggle,
  path,
  owner,
  onRemove,
  onRotate,
  otherTab,
  onLogOk,
  focus = false,
  onFocused = () => undefined,
  twin,
  profiles,
  acts,
}: {
  /** The same connector paired by address, over which its machine list is edited; `null` for one
   * that is only enrolled. */
  twin: AddressConnector | null;
  /** The profiles on it, through the cloud and by address. */
  profiles: readonly ProfileFacts[];
  acts: ConnectorActs;
  /** The header takes the focus once (a just enrolled connector). */
  focus?: boolean;
  onFocused?: () => void;
  row: ConnectorRow;
  open: boolean;
  onToggle: (next: boolean) => void;
  path: "cloud" | "lan";
  owner: boolean;
  onRemove: () => void;
  onRotate: () => Promise<void>;
  otherTab: string;
  /** OK on the log warning; the focus goes to the row's header (ux-notes 22.10). */
  onLogOk: () => void;
}) {
  const line = rowLine(row, path);
  const header = useRef<HTMLButtonElement>(null);
  useFreshEntry(twin, open);
  const list = enrolledList(row, twin, !isTauri);
  useEffect(() => {
    if (!focus) return;
    header.current?.focus();
    onFocused();
  }, [focus, onFocused]);
  const removable = owner && (row.state === "deleted" || row.state === "enrolledElsewhere");
  return (
    <ConnectorShell
      name={row.label}
      line={{ ...line, reachable: row.state === "ready" }}
      open={open}
      onToggle={onToggle}
      headerRef={header}
    >
      {list !== null ? (
        <ConnectorMachines
          connector={row.label}
          listKey={row.room}
          place={list.byAddress && twin !== null ? placeOf(twin) : null}
          machines={list.machines}
          facts={list.facts}
          profiles={profiles}
          acts={acts}
          onAddMine={(machine) => acts.addMine(machine, "", row.room)}
        />
      ) : null}
      <dl className="grid grid-cols-[80px_1fr] gap-x-2 gap-y-1 text-xs">
        {row.owner ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{W("label-belongs-to")}</dt>
            <dd>{row.owner}</dd>
          </>
        ) : null}
        {row.role ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{W("label-this-app")}</dt>
            <dd>{row.role === "Owner" ? W("role-owner") : W("role-member")}</dd>
          </>
        ) : null}
        {row.state === "ready" ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{W("label-path")}</dt>
            <dd>{path === "cloud" ? W("path-cloud") : W("path-lan")}</dd>
          </>
        ) : null}
        {row.fingerprint !== "" ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{W("label-key")}</dt>
            <dd className="select-text font-mono">{row.fingerprint}</dd>
          </>
        ) : null}
        {row.version !== "" ? (
          <>
            <dt className="text-[var(--panel-muted-fg)]">{W("label-version")}</dt>
            <dd>{`Curvyo connector ${row.version}`}</dd>
          </>
        ) : null}
        {removable ? (
          <dd className="col-span-2">
            <Tooltip content={T("remove-name", row.label)} side="bottom">
              <button type="button" aria-label={T("remove-name", row.label)} className={ICON} onClick={onRemove}>
                <Trash2 {...GLYPH} aria-hidden />
              </button>
            </Tooltip>
          </dd>
        ) : null}
        {row.behind ? (
          <dd role="status" className="col-span-2 text-[var(--panel-muted-fg)]">
            {W("keyring-behind")}
          </dd>
        ) : null}
        {owner && row.role === "Owner" && row.logWarning !== null ? (
          <LogWarningBlock
            row={row}
            warning={row.logWarning}
            onOk={() => {
              onLogOk();
              header.current?.focus();
            }}
          />
        ) : null}
        {twin !== null && twin.entry.paired !== null && !twin.thisComputer ? (
          <dd className="col-span-2">
            <ForgetPairingRow connector={row.label} profileId={twin.profileId} all={twin.profiles.map((p) => p.id)} />
          </dd>
        ) : null}
        {owner && !removable ? <RotateRow row={row} otherTab={otherTab} onRotate={onRotate} /> : null}
      </dl>
    </ConnectorShell>
  );
}
