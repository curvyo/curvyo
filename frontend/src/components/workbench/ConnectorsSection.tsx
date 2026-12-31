// The Machines tab's Connectors section (`specs/yccg-cloud` ux-notes 22.3, 22.4, 22.11; criteria
// 67, 69, 85, 90, 92): the device group's enrolled connectors, each a collapsible row with its
// state line, and Enrol for an owner. Present only while this device is in a device group on a
// cloud (criterion 90). Every word is `curvyo-ui-core`'s (`connector_cloud_text`,
// `connector_enrol_text`).
import { useOpenRows, writeOpen } from "@/hooks/useOpenRows";
import { type ProfileFacts, connectorDisplayName, profilesOn } from "@/lib/connectorViews";
import { useEffect, useRef, useState } from "react";
import { Plus, KeyRound } from "lucide-react";

import { GLYPH, SECTION_HEADING, iconButtonClass, fieldClass } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { BUTTON, APPLY } from "@/components/panel/devicesUi";
import type { ConnectorRow } from "@/lib/cloudConnectors";
import type { ConnectorsApi } from "@/hooks/useConnectors";
import type { EnrolApi } from "@/hooks/useEnrol";
import { ConnectorAddressRow, type AddressConnector } from "@/components/workbench/ConnectorAddressRow";
import { ConnectorEnrolledRow } from "@/components/workbench/ConnectorEnrolledRow";
import type { ConnectorActs } from "@/components/workbench/ConnectorMachines";
import { enrolledList, machinesOf } from "@/lib/connectorListRows";
import type { ListedMachine } from "@/lib/connectorSetup";
import { type Reader, useAddressConnectors } from "@/hooks/useAddressConnectors";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { connectorChannel } from "@/lib/cloudConnectors";
import { sameConnector } from "@/lib/connectorTransport";
import { isTauri } from "@/platform/host";
import { connector_cloud_text, connector_cloud_word, connector_enrol_wrong_code } from "@/wasm-bindings/curvyo_editor_wasm.js";

const ICON = iconButtonClass("plain", 28);
const W = connector_cloud_word;
const T = (key: string, a = "", b = "", c = "") => connector_cloud_text(key, a, b, c);

/** The code alphabet's characters a code holds (`0064` §6: Connect greys until 8). */
const CODE_LEN = 8;

/** The Enrol form (ux-notes 22.3): the code, the words to compare, the outcome. */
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

/** Follows one connector while the section shows: the first reader reads the pairing. */
function ConnectorReader({ profileId, address }: Reader) {
  useLinkEntry(profileId, address, true, true);
  return null;
}

/** An enrolled row and its connector paired by address are one (`yccg` 22.5): the key matches. */
function sameAs(row: ConnectorRow, connector: AddressConnector): boolean {
  return sameConnector(connector.entry.paired?.fingerprint ?? null, connectorChannel(row.room)?.lanSpki() ?? null);
}

/** The section; `pathOf` says which way the connector's machines go (the browser: always the
 * cloud). Absent without a connector and without a device group. */
export function ConnectorsSection({
  connectors,
  enrol,
  pathOf,
  otherTab,
  profiles,
  acts,
}: {
  connectors: ConnectorsApi;
  enrol: EnrolApi;
  pathOf: (room: string) => "cloud" | "lan";
  /** The other-tab sentence while this tab is not the browser's device, else "". */
  otherTab: string;
  profiles: readonly ProfileFacts[];
  acts: ConnectorActs;
}) {
  const address = useAddressConnectors(profiles);
  const enrolled = connectors.inGroup ? connectors.rows : [];
  const others = address.connectors.filter((c) => !enrolled.some((row) => sameAs(row, c)));
  const twinOf = (row: ConnectorRow) => address.connectors.find((c) => sameAs(row, c)) ?? null;
  /** The profiles on an enrolled connector: those of its room, and those that reach it by address. */
  const onRoom = (row: ConnectorRow) => [...profilesOn(`room:${row.room}`, profiles), ...(twinOf(row)?.profiles ?? [])];
  const countOf = (machines: readonly ListedMachine[] | null) => machines?.length ?? null;
  const { open, setOpen, toggle } = useOpenRows([
    ...enrolled.map((row) => ({ key: row.room, count: countOf(enrolledList(row, twinOf(row), !isTauri)?.machines ?? null) })),
    // Nothing heard yet is no list; an empty one is.
    ...others.map((c) => ({
      key: c.key,
      count: countOf(c.entry.machines === null && !c.local?.listed.length ? null : machinesOf(c)),
    })),
  ]);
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
  // This computer first, then by name.
  const listed = [
    ...enrolled.map((row) => ({ name: row.label, first: false, row, connector: null })),
    ...others.map((connector) => ({ name: connectorDisplayName(connector.entry.paired?.connectorName, connector.local?.name, connector.address), first: connector.thisComputer, row: null, connector })),
  ].sort((a, b) => Number(b.first) - Number(a.first) || a.name.localeCompare(b.name));
  const readers = address.readers.map((r) => <ConnectorReader key={`${r.connector} ${r.profileId}`} {...r} />);
  if (!connectors.inGroup && listed.length === 0) return <>{readers}</>;
  const cause = otherTab;
  return (
    <section aria-label={W("heading")} className="mt-6 flex flex-col gap-1">
      {readers}
      <div className="flex items-center justify-between">
        <h3 className={SECTION_HEADING}>{W("heading")}</h3>
        {connectors.inGroup && connectors.owner ? (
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
        {listed.map(({ row, connector }) =>
          row ? (
            <ConnectorEnrolledRow
              key={row.room}
              row={row}
              open={open.has(row.room)}
              onToggle={(next) => toggle(row.room, next)}
              path={pathOf(row.room)}
              owner={connectors.owner}
              onRemove={() => connectors.remove(row.room)}
              onRotate={() => connectors.rotate(row.room)}
              otherTab={otherTab}
              onLogOk={() => undefined}
              twin={twinOf(row)}
              profiles={onRoom(row)}
              acts={acts}
              focus={focusRoom === row.room}
              onFocused={() => setFocusRoom(null)}
            />
          ) : connector ? (
            <ConnectorAddressRow
              key={connector.key}
              connector={connector}
              open={open.has(connector.key)}
              onToggle={(next) => toggle(connector.key, next)}
              acts={acts}
            />
          ) : null,
        )}
      </ul>
    </section>
  );
}
