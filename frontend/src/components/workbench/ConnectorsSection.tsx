// The Machines tab's Connectors section (`specs/yccg-cloud` ux-notes 22.3, 22.4, 22.11; criteria
// 67, 69, 85, 90, 92): the device group's enrolled connectors, each a collapsible row with its
// state line, and Enrol for an owner. Present only while this device is in a device group on a
// cloud (criterion 90). Every word is `curvyo-ui-core`'s (`connector_cloud_text`,
// `connector_enrol_text`).
import { useEffect, useRef, useState } from "react";
import { ChevronDown, ChevronRight, CircleAlert, KeyRound, LoaderCircle, Plus, RotateCcwKey, Server, Trash2 } from "lucide-react";

import { GLYPH, SECTION_HEADING, SMALL_GLYPH, fieldClass, iconButtonClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { APPLY, ARMED, BUTTON, OUTLINE } from "@/components/panel/devicesUi";
import { useArm } from "@/hooks/useArm";
import { rotateCauseKey } from "@/lib/connectorRotate";
import type { ConnectorRow } from "@/lib/cloudConnectors";
import type { LogWarning } from "@/lib/connectorLogHeads";
import { rowStateKey } from "@/lib/connectorRowState";
import { acceptLogHeads } from "@/lib/cloudConnectors";
import type { ConnectorsApi } from "@/hooks/useConnectors";
import type { EnrolApi } from "@/hooks/useEnrol";
import {
  connector_cloud_text,
  connector_cloud_word,
  connector_enrol_wrong_code,
  connector_log_seen_at,
  connector_machine_state,
  connector_version_ok,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

const ICON = iconButtonClass("plain", 28);
const W = connector_cloud_word;
const T = (key: string, a = "", b = "", c = "") => connector_cloud_text(key, a, b, c);
const OPEN_KEY = "curvyo.connector-rows-open";
/** The code alphabet's characters a code holds (`0064` §6: Connect greys until 8). */
const CODE_LEN = 8;

/** The row's line 2 (ux-notes 22.4's table): its words and whether it is the failure look. */
function rowLine(row: ConnectorRow, path: "cloud" | "lan"): { text: string; failure: boolean } {
  const key = rowStateKey(row.state, row.version, connector_version_ok, row.status?.name ?? null);
  if (key === null) {
    const machine = connector_machine_state(row.status?.name ?? "Idle", row.status?.percent ?? -1);
    return { text: T("reachable-line", path, machine), failure: false };
  }
  return { text: W(key), failure: row.state === "notVerified" };
}

function readOpen(): Set<string> {
  try {
    return new Set(JSON.parse(window.localStorage.getItem(OPEN_KEY) ?? "[]") as string[]);
  } catch {
    return new Set();
  }
}

function writeOpen(open: Set<string>) {
  try {
    window.localStorage.setItem(OPEN_KEY, JSON.stringify([...open]));
  } catch {
    // A per-viewer convenience: nothing else depends on it.
  }
}

export function EnrolForm({ enrol, onClose }: { enrol: EnrolApi; onClose: () => void }) {
  const [code, setCode] = useState("");
  const [edited, setEdited] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const group = useRef<HTMLDivElement>(null);
  const step = enrol.step;
  const clean = code.replace(/[\s-]/g, "").toUpperCase();
  useEffect(() => {
    if (step.kind === "code") field.current?.focus();
    if (step.kind === "compare") group.current?.focus();
  }, [step.kind]);
  // A new failure shows the invalid look again until the next input.
  const [seenStep, setSeenStep] = useState(step);
  if (seenStep !== step) {
    setSeenStep(step);
    if (step.kind === "failed") setEdited(false);
  }
  const escape = (event: React.KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.preventDefault();
    if (step.kind === "compare") enrol.cancel();
    else {
      enrol.reset();
      onClose();
    }
  };
  if (step.kind === "compare") {
    const words = step.words;
    return (
      <div
        ref={group}
        role="group"
        tabIndex={-1}
        aria-label={T("enrol-group-name", step.name, words.join(" "))}
        onKeyDown={escape}
        className="flex flex-col gap-2 rounded-[8px] p-2"
        style={{ background: "var(--toolbar-bg)" }}
      >
        <p className="truncate text-sm">{T("enrol-heading", step.name)}</p>
        <p className="select-text font-mono text-xs text-[var(--panel-muted-fg)]">{step.fingerprint}</p>
        <p className="text-xs">{W("enrol-check-words")}</p>
        <div className="grid grid-cols-2 gap-1">
          {words.map((w) => (
            <span key={w} className="rounded-[6px] border border-[var(--panel-border)] px-2 py-1 text-base font-semibold">
              {w}
            </span>
          ))}
        </div>
        <p className="text-xs">{W("enrol-words-match")}</p>
        <p className="text-xs">{T("enrol-sees", step.name)}</p>
        <div className="flex gap-1">
          <button type="button" className={`${BUTTON} ${APPLY} w-[76px]`} onClick={enrol.pair}>
            {W("enrol-pair")}
          </button>
          <button type="button" className="h-7 rounded-[6px] border border-[var(--panel-border)] px-2 text-xs" onClick={enrol.cancel}>
            {W("enrol-words-differ")}
          </button>
        </div>
      </div>
    );
  }
  if (step.kind === "enrolling") {
    return (
      <p role="status" aria-busy="true" className="text-xs text-[var(--panel-muted-fg)]">
        {T("enrolling", step.name)}
      </p>
    );
  }
  const busy = step.kind === "connecting";
  const failure =
    step.kind === "failed"
      ? step.word === "wrong-code" && step.triesLeft !== null
        ? connector_enrol_wrong_code(step.triesLeft)
        : T("enrol-failure", step.word)
      : "";
  // The field keeps the invalid look after a failure until the next input (ux-notes 22.3).
  const invalid = failure !== "" && !edited;
  return (
    <div className="flex flex-col gap-1 rounded-[8px] p-2" style={{ background: "var(--toolbar-bg)" }} onKeyDown={escape}>
      <div className="flex items-center gap-1">
        <input
          ref={field}
          aria-label={W("enrol-code")}
          placeholder={W("enrol-code")}
          readOnly={busy}
          value={code}
          aria-invalid={invalid || undefined}
          onChange={(e) => {
            setCode(e.target.value);
            setEdited(true);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" && clean.length === CODE_LEN && !busy) enrol.connect(clean);
          }}
          className={fieldClass({ invalid, extra: "h-7 w-[212px] px-2 font-mono uppercase" })}
        />
        <Tooltip content={W("enrol-connect")} side="bottom">
          <button
            type="button"
            aria-label={W("enrol-connect")}
            aria-busy={busy}
            disabled={clean.length !== CODE_LEN || busy}
            className={ICON}
            onClick={() => enrol.connect(clean)}
          >
            <KeyRound {...GLYPH} aria-hidden />
          </button>
        </Tooltip>
      </div>
      {busy ? (
        <p role="status" className="text-xs text-[var(--panel-muted-fg)]">
          {W("enrol-connecting")}
        </p>
      ) : null}
      {failure !== "" ? (
        <div className="flex items-center gap-2">
          <p role="alert" className="text-xs text-[var(--field-invalid)]">
            {failure}
          </p>
          <button
            type="button"
            className="text-xs underline"
            onClick={() => {
              setCode("");
              enrol.reset();
              field.current?.focus();
            }}
          >
            {W("enrol-try-again")}
          </button>
        </div>
      ) : null}
    </div>
  );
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

function ConnectorRowView({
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
}: {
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
  useEffect(() => {
    if (!focus) return;
    header.current?.focus();
    onFocused();
  }, [focus, onFocused]);
  const Chevron = open ? ChevronDown : ChevronRight;
  const removable = owner && (row.state === "deleted" || row.state === "enrolledElsewhere");
  return (
    <li className="flex flex-col">
      <button
        ref={header}
        type="button"
        aria-expanded={open}
        aria-label={T("row-name", row.label, line.text)}
        onClick={() => onToggle(!open)}
        onKeyDown={(e) => {
          if (e.key === "ArrowRight") onToggle(true);
          if (e.key === "ArrowLeft") onToggle(false);
        }}
        className="flex min-h-10 items-center gap-2 rounded-[6px] px-1 text-left pointer-coarse:min-h-11"
      >
        <Chevron {...SMALL_GLYPH} aria-hidden />
        <Server {...GLYPH} aria-hidden />
        <span className="flex min-w-0 flex-col">
          <span className="truncate text-sm">{row.label}</span>
          <span
            className={`flex items-center gap-1 text-xs ${line.failure ? "text-[var(--destructive)]" : row.state === "ready" ? "text-[var(--toolbar-icon)]" : "text-[var(--panel-muted-fg)]"}`}
          >
            {line.failure ? <CircleAlert size={12} aria-hidden /> : null}
            {line.text}
          </span>
        </span>
      </button>
      {open ? (
        <dl className="ml-8 grid grid-cols-[80px_1fr] gap-x-2 gap-y-1 text-xs">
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
          {owner && !removable ? <RotateRow row={row} otherTab={otherTab} onRotate={onRotate} /> : null}
        </dl>
      ) : null}
    </li>
  );
}

/** The section; `pathOf` says which way the connector's machines go (the browser: always the
 * cloud). */
export function ConnectorsSection({
  connectors,
  enrol,
  pathOf,
  otherTab,
}: {
  connectors: ConnectorsApi;
  enrol: EnrolApi;
  pathOf: (room: string) => "cloud" | "lan";
  /** The other-tab sentence while this tab is not the browser's device, else "". */
  otherTab: string;
}) {
  const [open, setOpen] = useState(readOpen);
  const [form, setForm] = useState(false);
  const enrolButton = useRef<HTMLButtonElement>(null);
  // Pair ended with the stored record: the form closes (its code goes with it), the new row
  // opens and its header takes the focus once it is listed (ux-notes 22.3 step 3; UX review M3).
  const [focusRoom, setFocusRoom] = useState<string | null>(null);
  const [seenDone, setSeenDone] = useState(enrol.done);
  if (enrol.done !== seenDone) {
    setSeenDone(enrol.done);
    if (enrol.done !== null) {
      setForm(false);
      setFocusRoom(enrol.done);
      const next = new Set(open);
      next.add(enrol.done);
      setOpen(next);
      writeOpen(next);
    }
  }
  if (!connectors.inGroup) return null;
  const keep = (next: Set<string>) => {
    setOpen(next);
    writeOpen(next);
  };
  const cause = otherTab;
  return (
    <section aria-label={W("heading")} className="mt-6 flex flex-col gap-1">
      <div className="flex items-center justify-between">
        <h3 className={SECTION_HEADING}>{W("heading")}</h3>
        {connectors.owner ? (
          <Tooltip content={cause === "" ? W("enrol-name") : `${W("enrol-name")}\n${cause}`} side="bottom">
            <button
              ref={enrolButton}
              type="button"
              aria-label={W("enrol-name")}
              aria-description={cause === "" ? undefined : cause}
              aria-disabled={cause !== ""}
              className={ICON}
              onClick={() => {
                if (cause === "") setForm(true);
              }}
            >
              <Plus {...GLYPH} aria-hidden />
            </button>
          </Tooltip>
        ) : null}
      </div>
      {form ? (
        <EnrolForm
          enrol={enrol}
          onClose={() => {
            setForm(false);
            enrolButton.current?.focus();
          }}
        />
      ) : null}
      <ul role="list" className="flex flex-col gap-1">
        {connectors.rows.map((row) => (
          <ConnectorRowView
            key={row.room}
            row={row}
            open={open.has(row.room)}
            onToggle={(next) => {
              const copy = new Set(open);
              if (next) copy.add(row.room);
              else copy.delete(row.room);
              keep(copy);
            }}
            path={pathOf(row.room)}
            owner={connectors.owner}
            onRemove={() => connectors.remove(row.room)}
            onRotate={() => connectors.rotate(row.room)}
            otherTab={otherTab}
            onLogOk={() => undefined}
            focus={focusRoom === row.room}
            onFocused={() => setFocusRoom(null)}
          />
        ))}
      </ul>
    </section>
  );
}
