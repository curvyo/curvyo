import { CircleAlert, Copy, LoaderCircle, Power, RefreshCw } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { EntryField } from "@/components/panel/EntryField";
import { Tooltip } from "@/components/ui/tooltip";
import { MachineKindRow, ProgramRows, TEXT_BUTTON } from "@/components/workbench/ConnectorProgramRows";
import { FixedLine, TextRows } from "@/components/workbench/ConnectorSetup";
import { ARMED_DESTRUCTIVE_BUTTON, GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { useArm } from "@/hooks/useArm";
import { useLinkEntry } from "@/hooks/useLinkEntry";
import { useLocalConnector } from "@/hooks/useLocalConnector";
import {
  APPLIES_AT_NEXT_START,
  COMMAND,
  DEFAULT_FORM,
  type Form,
  type Issue,
  NO_PORTS,
  FAKE_NAME,
  NETWORK_NAME,
  programForm,
  pickPort,
  portRows,
  controllerValue,
  kindOfFamily,
  startButton,
  tomlPlace,
  tomlText,
} from "@/lib/connectorLaunch";
import { PLATFORM, isTauri } from "@/platform/host";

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
}

const HEADING = "text-sm text-[var(--toolbar-icon)]";

/**
 * The "Connector program" group of a laser machine's Connection group (`specs/0169`): on the
 * desktop with an empty or local Connector address the Start form, otherwise the copy form.
 */
export function ConnectorProgram(props: Props) {
  const start = programForm(isTauri, props.address) === "start";
  // On the desktop, another computer's connector has the setup form of the Connector group once it
  // is paired or in maintenance mode; the Copy form shows until then (Frage fy9f, default B).
  const entry = useLinkEntry(props.profileId, props.address, false, false);
  if (!start && isTauri && (entry.paired !== null || entry.maintenance)) return null;
  return (
    <section aria-label="Connector program" className="mt-1 flex flex-col gap-1">
      {start ? <StartForm {...props} /> : <CopyForm profileName={props.profileName} family={props.family} />}
    </section>
  );
}

function StartForm(props: Props) {
  const model = useLocalConnector(props);
  const { form, view } = model;
  const kind = view?.status.kind ?? null;
  const button = startButton({
    status: kind,
    working: model.working,
    issue: model.issue,
    jobRunning: model.jobRunning,
  });
  const arm = useArm("stop-connector-program");
  const slot = useRef<HTMLButtonElement>(null);
  const shownAt = useRef(0);
  useEffect(() => {
    shownAt.current = Date.now();
  }, [button.label]);
  // The frozen rows replace Machine kind, Controller and Detect ports: a focus on one of them goes
  // to the Start or Stop button instead of to the page.
  const fixedNow = model.otherKind?.kind === "fixed";
  const seenFixed = useRef(fixedNow);
  // A removed control fires no blur, so the flag still says where the focus was.
  const inRows = useRef(false);
  useEffect(() => {
    if (fixedNow && !seenFixed.current && inRows.current) {
      slot.current?.focus({ preventScroll: true });
      inRows.current = false;
    }
    seenFixed.current = fixedNow;
  }, [fixedNow]);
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
  const name = armedNow ? "Press again to stop connector program and the running job" : button.name;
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
        {model.pending ? <span className="sr-only">{APPLIES_AT_NEXT_START}</span> : null}
      </p>
      {model.pending ? <p className="text-xs text-[var(--panel-muted-fg)]">{APPLIES_AT_NEXT_START}</p> : null}
      <div className="contents" onFocusCapture={() => (inRows.current = true)} onBlurCapture={() => (inRows.current = false)}>
      {model.otherKind?.kind === "fixed" ? (
        <>
          <TextRows rows={model.otherKind.rows} />
          <FixedLine line={model.otherKind.line} />
          <ProgramRows
            form={form}
            onForm={model.setForm}
            onListenPort={model.setListenPort}
            onRefused={(issue: Issue, refused: boolean) => model.setRefused(issue, refused)}
            frozen
            serial={null}
          />
        </>
      ) : model.otherKind?.kind === "text" ? (
        <>
          <TextRows rows={model.otherKind.rows} />
          <p className="text-xs text-[var(--panel-muted-fg)]">{model.otherKind.line}</p>
        </>
      ) : (
      <ProgramRows
        form={form}
        onForm={model.setForm}
        head={<MachineKindRow form={form} onForm={model.setForm} />}
        onListenPort={model.setListenPort}
        onRefused={(issue: Issue, refused: boolean) => model.setRefused(issue, refused)}
        serial={
          <div className="flex items-start gap-1">
            <div className="w-[196px]">
              <InlinePickList
                label={`Controller: ${controllerValue(form)}`}
                className={`${TEXT_BUTTON} w-full justify-between`}
                rows={portRows(model.ports, form)}
                emptyNote={model.ports.length === 0 ? NO_PORTS : undefined}
                onOpen={model.detect}
                onPick={(id) => model.setForm(pickPort(form, id))}
              />
            </div>
            <SymbolButton name="Detect ports" enabled busy={model.detecting} onPress={model.detect}>
              <RefreshCw {...GLYPH} />
            </SymbolButton>
          </div>
        }
      />
      )}
      </div>
    </>
  );
}

/** What the browser build and a remote address show: the rows, and the text to copy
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
        head={<MachineKindRow form={form} onForm={setForm} />}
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
              <EntryField
                label="Serial port"
                prefix="Serial port"
                shown={form.port}
                mixed={false}
                width={228}
                align="left"
                inputMode="text"
                commitOnBlur
                onSubmit={(port) => {
                  setForm({ ...form, port: port.trim() });
                  return "committed";
                }}
                messages={{}}
                onReturnFocus={() => {}}
              />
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
