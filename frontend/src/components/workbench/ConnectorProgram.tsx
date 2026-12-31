import { CircleAlert, Copy, LoaderCircle, Power, RefreshCw } from "lucide-react";
import { type ReactNode, type RefObject, useCallback, useEffect, useMemo, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { Tooltip } from "@/components/ui/tooltip";
import { ControllerPick, SerialPortField } from "@/components/workbench/ControllerPick";
import { MachineKindRow, ProgramRows, TEXT_BUTTON } from "@/components/workbench/ConnectorProgramRows";
import { FixedLine, SetupForm, TextForm, TextRows } from "@/components/workbench/ConnectorSetup";
import { ARMED_DESTRUCTIVE_BUTTON, GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { useArm } from "@/hooks/useArm";
import { useConnectorSetup } from "@/hooks/useConnectorSetup";
import { useFocusKeeper } from "@/hooks/useFocusKeeper";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { type LocalConnectorModel, useLocalConnector } from "@/hooks/useLocalConnector";
import {
  COMMAND,
  DEFAULT_FORM,
  type Form,
  type Issue,
  FAKE_NAME,
  NETWORK_NAME,
  NOBODY,
  programForm,
  kindOfFamily,
  startButton,
  tomlPlace,
  tomlText,
} from "@/lib/connectorLaunch";
import { usedByOf } from "@/lib/connectorUsedBy";
import { PLATFORM, isTauri } from "@/platform/host";
import { connector_stop_armed } from "@/wasm-bindings/curvyo_editor_wasm.js";

interface Props {
  profileId: string;
  profileName: string;
  /** The machine's Connector address as committed. */
  address: string;
  /** The profile's stored Controller port and Baud rate, which seed a first form (criterion 28). */
  stored: { port: string; baud: number };
  /** The machine's family: a fresh form is a Mill on a CNC body, else a Laser (`specs/crx6` X5). */
  family: string;
  onAddress: (address: string) => void;
  /** The machine id the profile's record holds, `null` for none. */
  machineId: string | null;
  /** The Machine pick when there is something to choose (`specs/0177`). */
  pick?: ReactNode;
  /** No machine is bound: the machine's rows are absent. */
  unbound?: boolean;
  /** This computer's connector started: its port, the one before (0 when unchanged or unknown)
   * and its machines' ids. */
  onStarted: (port: number, oldPort: number, machines: string[]) => void;
}

const HEADING = "text-sm text-[var(--toolbar-icon)]";

/**
 * The "Connector program" group of a machine's Connection group (`specs/0169`): on the desktop the
 * form of this computer's connector with an empty or local Connector address, in the browser the
 * copy form. Another computer's connector has its form in the Connector group.
 */
export function ConnectorProgram(props: Props) {
  const [opened] = useState(props.address);
  const kind = programForm(isTauri, props.address);
  if (kind === null) return null;
  return (
    <section aria-label="Connector program" className="mt-1 flex flex-col gap-1">
      {kind === "start" ? <LocalForm {...props} typed={props.address !== opened} /> : <CopyForm profileName={props.profileName} family={props.family} />}
    </section>
  );
}

/** Start or Stop with the status under it, then the rows: a draft that Start writes while the
 * connector is stopped, the running connector's own with Apply while it runs (`specs/0177` 6.2). */
function LocalForm(props: Props & { typed: boolean }) {
  const { profileId, machineId, address, unbound = false } = props;
  const model = useLocalConnector(props);
  const entry = useLinkEntry(profileId, address, false, false);
  const setup = useConnectorSetup({
    profileId,
    machineId,
    unbound,
    profileName: props.profileName,
    address,
    here: true,
    several: (model.view?.listed.length ?? 0) > 1,
    paired: model.running,
    maintenance: null,
    state: entry.status?.state ?? null,
    linkLost: entry.lost,
    tested: 0,
    kind: kindOfFamily(props.family),
    onApplied: model.refresh,
  });
  const slot = useRef<HTMLButtonElement>(null);
  const toSlot = () => slot.current?.focus({ preventScroll: true });
  // Rows that were not applied when the connector stopped are the draft of its next start.
  const ran = useRef(model.running);
  const keepDraft = setup.changed ? setup.form : null;
  useEffect(() => {
    if (ran.current && !model.running && keepDraft !== null) model.setForm(keepDraft);
    ran.current = model.running;
  }, [model, keepDraft]);
  const keeper = useFocusKeeper(`${model.running} ${model.otherKind?.kind}`, () => {
    if (!unbound) toSlot();
  });
  const next = model.view?.nextStart;
  return (
    <>
      <StartRow model={model} unbound={unbound} slot={slot} />
      <div className="contents" {...keeper}>
        {model.running ? (
          <SetupForm
            model={setup}
            pick={props.pick}
            unbound={unbound}
            here
            nextStart={next !== undefined && (next.listenPort || next.reachable || next.advertise)}
            fallback={toSlot}
          />
        ) : (
          <DraftForm key={model.seedKey} model={model} pick={props.pick} unbound={unbound} machineId={machineId} />
        )}
      </div>
    </>
  );
}

/** The heading with Start or Stop, and the status line under it. */
function StartRow({ model, unbound, slot }: { model: LocalConnectorModel; unbound: boolean; slot: RefObject<HTMLButtonElement | null> }) {
  const { view } = model;
  const button = startButton({
    status: view?.status.kind ?? null,
    working: model.working,
    // A profile without a machine does not grey Start: it acts on the connector (`specs/0177`).
    issue: unbound ? null : model.issue,
    jobRunning: model.jobRunning,
  });
  const arm = useArm("stop-connector-program");
  const shownAt = useRef(0);
  useEffect(() => {
    shownAt.current = Date.now();
  }, [button.label]);
  const press = () => {
    // A press within 400 ms of the label change is ignored (a double click cannot start and stop).
    if (!button.enabled || Date.now() - shownAt.current < 400) return;
    if (button.label === "Start") model.start();
    else if (model.jobRunning) arm.press(() => {
        model.stop(true);
        return "";
      });
    else model.stop(false);
  };
  const failure = !model.working && view?.look === "failure";
  const armedNow = button.armed && arm.armed;
  const armedName =
    model.runningNames.length > 0
      ? connector_stop_armed(JSON.stringify(model.runningNames))
      : "Press again to stop connector program and the running job";
  const name = armedNow ? armedName : button.name;
  return (
    <>
      <div className="flex h-7 items-center justify-between" {...arm.zone}>
        <h4 className={HEADING}>Connector program</h4>
        <Tooltip
          side="left"
          content={
            <>
              <div>{name}</div>
              {button.cause ? <div className="text-muted-foreground">{button.cause}</div> : null}
            </>
          }
        >
          <button
            ref={slot}
            type="button"
            aria-label={name}
            aria-disabled={!button.enabled}
            aria-busy={button.busy || undefined}
            aria-description={button.cause ?? undefined}
            {...(armedNow ? arm.control : {})}
            className={armedNow ? `${TEXT_BUTTON} ${ARMED_DESTRUCTIVE_BUTTON}` : `${TEXT_BUTTON} aria-disabled:opacity-40 aria-disabled:hover:bg-transparent`}
            onClick={press}
          >
            {button.busy ? <LoaderCircle {...GLYPH} className="animate-spin" /> : <Power {...GLYPH} />}
            {button.label}
          </button>
        </Tooltip>
      </div>
      <p
        role="status"
        className={`flex items-start gap-1 text-xs [overflow-wrap:anywhere] ${failure ? "text-[var(--destructive)]" : model.working || view?.look === "muted" ? "text-[var(--panel-muted-fg)]" : "text-[var(--toolbar-icon)]"}`}
      >
        {failure ? <CircleAlert {...SMALL} className="mt-0.5 shrink-0" /> : null}
        <span>{model.statusText}</span>
      </p>
    </>
  );
}

/** The rows of a stopped connector, which Start writes. */
function DraftForm({ model, pick, unbound, machineId }: { model: LocalConnectorModel; pick?: ReactNode; unbound: boolean; machineId: string | null }) {
  const { form, setForm, devices } = model;
  const other = unbound ? null : model.otherKind;
  // The only machine of a file that names none has no id: its own device is not another's.
  const usedBy = useMemo(() => (machineId === null ? NOBODY : usedByOf(devices.taken, machineId)), [devices, machineId]);
  if (other?.kind === "text") return <TextForm view={other} pick={pick} />;
  return (
    <ProgramRows
      form={form}
      onForm={setForm}
      kind={
        other?.kind === "fixed" ? (
          <>
            <TextRows rows={other.rows} />
            <FixedLine line={other.line} />
          </>
        ) : (
          <MachineKindRow form={form} onForm={setForm} />
        )
      }
      pick={pick}
      unbound={unbound}
      usedBy={usedBy}
      frozen={other?.kind === "fixed"}
      onListenPort={model.setListenPort}
      onRefused={model.setRefused}
      serial={
        <ControllerPick
          form={form}
          onForm={setForm}
          ports={devices.ports}
          usedBy={usedBy}
          onRefused={model.setRefused}
          detect={model.detect}
          detectButton={
            <SymbolButton name="Detect ports" enabled busy={model.detecting} onPress={model.detect}>
              <RefreshCw {...GLYPH} />
            </SymbolButton>
          }
        />
      }
    />
  );
}

/** What the browser build shows: the rows, and the text to copy
 * (criterion 18). Nothing here starts, writes or opens anything. */
function CopyForm({ profileName, family }: { profileName: string; family: string }) {
  const [form, setForm] = useState<Form>({ ...DEFAULT_FORM, machineKind: kindOfFamily(family) });
  const [, setRefused] = useState<ReadonlySet<Issue>>(new Set());
  const text = tomlText(form, profileName, tomlPlace(PLATFORM, navigator.userAgent));
  const controller =
    form.controller === "serial"
      ? "Serial port"
      : form.controller === "network"
        ? NETWORK_NAME
        : form.controller === "fake"
          ? FAKE_NAME
          : "none";
  return (
    <>
      <div className="flex h-7 items-center">
        <h4 className={HEADING}>Connector program</h4>
      </div>
      <ProgramRows
        form={form}
        onForm={setForm}
        kind={<MachineKindRow form={form} onForm={setForm} />}
        onListenPort={(listenPort) => setForm({ ...form, listenPort })}
        onRefused={(issue, refused) =>
          setRefused((old) => {
            const next = new Set(old);
            if (refused) next.add(issue);
            else next.delete(issue);
            return next;
          })
        }
        serial={
          <div className="flex flex-col gap-1">
            <InlinePickList
              label={`Controller: ${controller}`}
              className={`${TEXT_BUTTON} w-[228px] justify-between`}
              rows={[
                { id: "serial", name: "Serial port", detail: "" },
                { id: "network", name: NETWORK_NAME, detail: "" },
                { id: "fake", name: FAKE_NAME, detail: "" },
              ]}
              onPick={(id) => setForm({ ...form, controller: id === "fake" ? "fake" : id === "network" ? "network" : "serial" })}
            />
            {form.controller === "serial" ? (
              <SerialPortField shown={form.port} width={228} onCommit={(port) => setForm({ ...form, port })} />
            ) : null}
          </div>
        }
      />
      {text === null ? null : <CopyBlock title="connector.toml" text={text} />}
      <CopyBlock title="Command" text={COMMAND} />
    </>
  );
}

/** A titled, read-only block and its Copy button: "Copied" for 2 s, or "Select and copy" with the
 * block's text selected when the clipboard refuses (UX notes section 9). */
function CopyBlock({ title, text }: { title: string; text: string }) {
  const [label, setLabel] = useState("Copy");
  const block = useRef<HTMLPreElement>(null);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const copy = useCallback(() => {
    const done = () => {
      setLabel("Copied");
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setLabel("Copy"), 2000);
    };
    const refused = () => {
      const node = block.current;
      if (node) window.getSelection()?.selectAllChildren(node);
      setLabel("Select and copy");
    };
    if (!navigator.clipboard) refused();
    else navigator.clipboard.writeText(text).then(done, refused);
  }, [text]);
  return (
    <div className="mt-1 flex flex-col gap-1">
      <div className="flex h-7 items-center justify-between">
        <span className="text-xs text-[var(--panel-muted-fg)]">{title}</span>
        <button type="button" aria-label={`Copy ${title}`} className={`${TEXT_BUTTON} min-w-[116px] justify-center`} onClick={copy}>
          <Copy {...GLYPH} />
          <span role="status" aria-live="polite">
            {label}
          </span>
        </button>
      </div>
      <pre
        ref={block}
        aria-label={title}
        className="select-text whitespace-pre-wrap rounded-md border border-[var(--field-border)] bg-[var(--field-bg)] p-2 font-mono text-xs [overflow-wrap:anywhere]"
      >
        {text}
      </pre>
    </div>
  );
}
