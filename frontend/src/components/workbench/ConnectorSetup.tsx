import { CircleAlert, Lock, LoaderCircle, RefreshCw } from "lucide-react";
import { type ReactNode, useEffect, useId, useMemo, useRef, useState } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import { ControllerPick } from "@/components/workbench/ControllerPick";
import {
  MachineKindRow,
  ProgramRows,
  TEXT_BUTTON,
} from "@/components/workbench/ConnectorProgramRows";
import { GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { type ConnectorSetupModel } from "@/hooks/useConnectorSetup";
import { useFocusKeeper } from "@/hooks/useFocusKeeper";
import { NOBODY } from "@/lib/connectorLaunch";
import { usedByOf } from "@/lib/connectorUsedBy";
import { NOT_CONNECTED, type SetupRow, type SetupView } from "@/lib/connectorSetup";
import { fingerprintLines } from "@/lib/connectorText";

const HEADING = "text-sm text-[var(--toolbar-icon)]";
const APPLY_LOOK =
  "!bg-[var(--toolbar-icon-active-bg)] !text-[var(--toolbar-icon-active-fg)] hover:!bg-[var(--toolbar-icon-active-bg)]";

/** What the form of a running connector needs of its place. */
interface FormProps {
  model: ConnectorSetupModel;
  /** The Machine pick when there is something to choose (`specs/0177` ux-notes 5.3). */
  pick?: ReactNode;
  /** No machine is bound: the machine's rows are absent. */
  unbound?: boolean;
  /** The connector runs on this computer: Listen port, Reachable and Announce show too. */
  here?: boolean;
  /** One of those three waits for the next start. */
  nextStart?: boolean;
  /** The key a connector in maintenance mode showed; shown just above the slot. */
  fingerprint?: string | null;
  /** The pick's Test answered maintenance mode: the focus goes to the form's first row once. */
  focusFirst?: boolean;
  onFocusedFirst?: () => void;
  /** Where the focus goes when the control that has it leaves: Test connection, or Start/Stop. */
  fallback: () => void;
}

/**
 * The "Connector program" group of a connector on another computer (`specs/crx6` slice 1, UX notes
 * sections 2 to 5): the setup as the connector holds it, changed here and applied with one press;
 * a member's or a foreign controller's setup as text; for a connector in maintenance mode the
 * first setup with the key it showed. The decision which of these it is, is the host's.
 */
export function ConnectorSetup(props: FormProps) {
  const { view, readFailure } = props.model;
  if (view === null && readFailure === null && !props.unbound) return null;
  if (view?.kind === "absent") return null;
  return (
    <section aria-label="Connector program" className="mt-1 flex flex-col gap-1">
      <div className="flex h-7 items-center">
        <h4 className={HEADING}>Connector program</h4>
      </div>
      <SetupForm {...props} />
    </section>
  );
}

/** The form of a running connector without its heading: the connector's part, the Machine pick,
 * the machine's part and the Apply slot (`specs/0177` ux-notes 6). */
export function SetupForm(props: FormProps) {
  const { model, pick, unbound = false, fallback } = props;
  const { view } = model;
  const shape = `${view?.kind ?? "none"} ${unbound} ${pick !== undefined}`;
  // Without a machine the pick takes the focus (`ConnectorGroup`).
  const keeper = useFocusKeeper(shape, () => {
    if (!unbound) fallback();
  });
  return (
    <div className="contents" {...keeper}>
      {view === null || view.kind === "absent" ? (
        <>
          {model.readFailure === null ? null : <Failure text={model.readFailure} polite />}
          {pick}
        </>
      ) : view.kind === "text" ? (
        <TextForm view={view} pick={pick} />
      ) : (
        <Fields {...props} unbound={unbound} fixed={view.kind === "fixed" ? view : null} />
      )}
    </div>
  );
}

/** The rows of a viewer who cannot edit them: the connector's name, the pick, then the machine's. */
export function TextForm({ view, pick }: { view: Extract<SetupView, { kind: "text" }>; pick?: ReactNode }) {
  const line = <p className="text-xs text-[var(--panel-muted-fg)]">{view.line}</p>;
  const connector = view.rows.filter((row) => row.label === "Name");
  return (
    <>
      {view.cause === "ownerNeeded" ? line : null}
      {connector.length > 0 ? <TextRows rows={connector} /> : null}
      {pick}
      <TextRows rows={view.rows.filter((row) => row.label !== "Name")} />
      {view.cause === "otherKind" ? line : null}
    </>
  );
}

/** Label and value as plain text, the trust block's look. */
export function TextRows({ rows }: { rows: SetupRow[] }) {
  return (
    <dl className="grid select-text grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
      {rows.map(({ label, value }) => (
        <div key={label} className="contents">
          <dt className="text-[var(--panel-muted-fg)]">{label}</dt>
          <dd className="m-0 text-[var(--toolbar-icon)] [overflow-wrap:anywhere]">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

/** The failure line; `polite` is a read failure at first load, which is not an alert. */
function Failure({ text, id, polite = false }: { text: string | null; id?: string; polite?: boolean }) {
  return (
    <>
      <p
        id={id}
        role="status"
        className="flex items-start gap-1 text-xs text-[var(--destructive)] [overflow-wrap:anywhere]"
      >
        {text ? <CircleAlert {...SMALL} className="mt-0.5 shrink-0" /> : null}
        <span>{text}</span>
      </p>
      {polite ? null : (
        <p role="alert" className="sr-only">
          {text}
        </p>
      )}
    </>
  );
}

/** The lock line's look: `Lock` 12 px, then 12 px muted text (`3q0n`, UX notes section 6). */
export function FixedLine({ line }: { line: string }) {
  return (
    <p className="flex items-start gap-1 text-xs text-[var(--panel-muted-fg)]">
      <Lock {...SMALL} className="mt-0.5 shrink-0" />
      <span>{line}</span>
    </p>
  );
}

/** Focuses `row` and scrolls the panel no further than it takes to show it. */
function focusInView(row: HTMLElement | null | undefined) {
  row?.focus({ preventScroll: true });
  row?.scrollIntoView({ block: "nearest" });
}

function Fields({
  model,
  fixed,
  fingerprint = null,
  fallback,
  focusFirst = false,
  onFocusedFirst,
  pick,
  unbound,
  here = false,
  nextStart = false,
}: FormProps & {
  /** A fixed machine: its frozen values as text, and why. */
  fixed: Extract<SetupView, { kind: "fixed" }> | null;
}) {
  // Where the focus goes after a successful Apply or Cancel: the form's first row.
  const firstRow = useRef<HTMLDivElement>(null);
  const { form, setForm, devices } = model;
  const usedBy = useMemo(() => (model.machine === "" && here ? NOBODY : usedByOf(devices.taken, model.machine)), [devices, model.machine, here]);
  const locked = model.applying;
  // A closed setup window: the form stays as it is, read-only in place (UX notes 13.3).
  const readOnly = locked || model.windowClosed;
  const failureId = useId();
  // The rows take the focus only once they are drawn without `inert` again.
  const [settled, setSettled] = useState(0);
  useEffect(() => {
    if (settled > 0) focusInView(firstRow.current?.querySelector<HTMLElement>("input, button"));
  }, [settled]);
  // The form mounts after Test's answer, so the focus waits for it here (as after an Apply).
  useEffect(() => {
    if (!focusFirst) return;
    focusInView(firstRow.current?.querySelector<HTMLElement>("input"));
    onFocusedFirst?.();
    // Only a new request counts.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [focusFirst]);
  return (
    <div ref={firstRow} tabIndex={-1} className="flex flex-col gap-1 outline-none" aria-busy={locked || undefined}>
      <div inert={readOnly || undefined} className="contents">
      <ProgramRows
        failureId={failureId}
        form={form}
        onForm={setForm}
        onListenPort={(listenPort) => setForm({ ...form, listenPort })}
        onRefused={model.setRefused}
        remote={!here}
        nextStart={nextStart}
        usedBy={usedBy}
        unbound={unbound}
        frozen={fixed !== null}
        flagged={model.failedIssue}
        pick={pick}
        kind={
          fixed === null ? (
            <MachineKindRow form={form} onForm={setForm} />
          ) : (
            <>
              <TextRows rows={fixed.rows} />
              <FixedLine line={fixed.line} />
            </>
          )
        }
        serial={
          <ControllerPick
            form={form}
            onForm={setForm}
            ports={devices.ports}
            usedBy={usedBy}
            onRefused={model.setRefused}
            detect={model.detect}
            detectButton={
              <SymbolButton
                name="Detect ports"
                enabled={!model.linkLost}
                cause={model.linkLost ? NOT_CONNECTED : null}
                busy={model.detecting}
                onPress={model.detect}
              >
                <RefreshCw {...GLYPH} />
              </SymbolButton>
            }
          />
        }
      />
      </div>
      {fingerprint !== null ? <KeyLine fingerprint={fingerprint} /> : null}
      <Slot
        model={model}
        onDone={() => setSettled((n) => n + 1)}
        onOwnerRequired={fallback}
        onSettled={fallback}
      />
      <Failure text={model.failure} id={failureId} />
    </div>
  );
}

/** The key the connector showed, as the trust block prints it. */
function KeyLine({ fingerprint }: { fingerprint: string }) {
  const [first, second] = fingerprintLines(fingerprint);
  return (
    <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
      <dt className="text-[var(--panel-muted-fg)]">Key</dt>
      <dd className="m-0 text-[var(--toolbar-icon)]">
        <span className="select-text font-mono tabular-nums">
          {first}
          <br />
          {second}
        </span>
      </dd>
    </dl>
  );
}

/** The kept 28 px place: the state text left, Cancel and Apply right while something differs. */
function Slot({
  model,
  onDone,
  onOwnerRequired,
  onSettled,
}: {
  model: ConnectorSetupModel;
  onDone: () => void;
  onOwnerRequired: () => void;
  /** A refused Apply left nothing to apply: the button is gone, the focus goes on. */
  onSettled: () => void;
}) {
  const showApply = model.changed || model.firstSetup;
  const showCancel = model.changed && !model.firstSetup;
  const greyed = model.cause !== null;
  const disabled = greyed || model.applying;
  return (
    <div className="flex h-7 items-center justify-between gap-1">
      <span role="status" className="text-xs text-[var(--panel-muted-fg)]">
        {model.slot}
      </span>
      <div className="flex items-center gap-1">
        {showCancel ? (
          <button
            type="button"
            aria-disabled={model.applying}
            className={`${TEXT_BUTTON} w-16 justify-center aria-disabled:opacity-40`}
            onClick={() => {
              if (model.applying) return;
              model.cancel();
              onDone();
            }}
          >
            Cancel
          </button>
        ) : null}
        {showApply ? (
          <Tooltip
            side="left"
            content={
              <>
                <div>Apply</div>
                {model.cause ? <div className="text-muted-foreground">{model.cause}</div> : null}
              </>
            }
          >
            <button
              type="button"
              aria-label="Apply"
              aria-disabled={disabled}
              aria-busy={model.applying || undefined}
              aria-description={model.cause ?? undefined}
              className={`${TEXT_BUTTON} ${APPLY_LOOK} w-16 justify-center aria-disabled:opacity-40`}
              onClick={() => {
                if (disabled) return;
                // A first setup moves the focus on to Test connection, not back into the form.
                const first = model.firstSetup;
                void model.apply().then((answer) => {
                  if (answer === "shown" && !first) onDone();
                  else if (answer === "ownerRequired") onOwnerRequired();
                  else if (answer === "settled") onSettled();
                });
              }}
            >
              {model.applying ? <LoaderCircle {...GLYPH} className="animate-spin" /> : "Apply"}
            </button>
          </Tooltip>
        ) : null}
      </div>
    </div>
  );
}
