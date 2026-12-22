import { CircleAlert, Lock, LoaderCircle, RefreshCw } from "lucide-react";
import { type RefObject, useEffect, useId } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { Tooltip } from "@/components/ui/tooltip";
import {
  MachineKindRow,
  NameRow,
  ProgramRows,
  TEXT_BUTTON,
} from "@/components/workbench/ConnectorProgramRows";
import { GLYPH, SMALL } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { type ConnectorSetupModel } from "@/hooks/useConnectorSetup";
import { NO_PORTS, controllerValue, pickPort, portRows } from "@/lib/connectorLaunch";
import { NOT_CONNECTED, type SetupRow, type SetupView } from "@/lib/connectorSetup";
import { fingerprintLines } from "@/lib/connectorText";

const HEADING = "text-sm text-[var(--toolbar-icon)]";
const APPLY_LOOK =
  "!bg-[var(--toolbar-icon-active-bg)] !text-[var(--toolbar-icon-active-fg)] hover:!bg-[var(--toolbar-icon-active-bg)]";

/**
 * The "Connector program" group of a connector on another computer (`specs/crx6` slice 1, UX notes
 * sections 2 to 5): the setup as the connector holds it, changed here and applied with one press;
 * a member's or a foreign controller's setup as text; for a connector in maintenance mode the
 * first setup with the key it showed. The decision which of these it is, is the host's.
 */
export function ConnectorSetup({
  model,
  fingerprint,
  firstRow,
  testButton,
  focusFirst = false,
  onFocusedFirst,
}: {
  model: ConnectorSetupModel;
  /** The pick's Test answered maintenance mode: the focus goes to the form's first row once. */
  focusFirst?: boolean;
  onFocusedFirst?: () => void;
  /** The key a connector in maintenance mode showed; shown just above the slot. */
  fingerprint: string | null;
  /** Where the focus goes after a successful Apply or Cancel: the form's first row. */
  firstRow: RefObject<HTMLDivElement | null>;
  /** Where it goes after a first setup, and when the role changed under the form. */
  testButton: RefObject<HTMLButtonElement | null>;
}) {
  const { view } = model;
  if (view === null && model.readFailure === null) return null;
  if (view?.kind === "absent") return null;
  return (
    <section aria-label="Connector program" className="mt-1 flex flex-col gap-1">
      <div className="flex h-7 items-center">
        <h4 className={HEADING}>Connector program</h4>
      </div>
      {view === null ? <Failure text={model.readFailure} polite /> : null}
      {view?.kind === "text" ? (
        <>
          {view.cause === "ownerNeeded" ? <p className="text-xs text-[var(--panel-muted-fg)]">{view.line}</p> : null}
          <TextRows rows={view.rows} />
          {view.cause === "otherKind" ? <p className="text-xs text-[var(--panel-muted-fg)]">{view.line}</p> : null}
        </>
      ) : null}
      {view?.kind === "form" || view?.kind === "fixed" ? (
        <Fields
          model={model}
          fixed={view.kind === "fixed" ? view : null}
          fingerprint={fingerprint}
          firstRow={firstRow}
          testButton={testButton}
          focusFirst={focusFirst}
          onFocusedFirst={onFocusedFirst}
        />
      ) : null}
    </section>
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

function Fields({
  model,
  fixed,
  fingerprint,
  firstRow,
  testButton,
  focusFirst,
  onFocusedFirst,
}: {
  model: ConnectorSetupModel;
  focusFirst: boolean;
  onFocusedFirst: (() => void) | undefined;
  /** A fixed machine: its frozen values as text, and why. */
  fixed: Extract<SetupView, { kind: "fixed" }> | null;
  fingerprint: string | null;
  firstRow: RefObject<HTMLDivElement | null>;
  testButton: RefObject<HTMLButtonElement | null>;
}) {
  const { form, setForm, ports } = model;
  const locked = model.applying;
  // A closed setup window: the form stays as it is, read-only in place (UX notes 13.3).
  const readOnly = locked || model.windowClosed;
  const failureId = useId();
  // The form mounts after Test's answer, so the focus waits for it here (as after an Apply).
  useEffect(() => {
    if (!focusFirst) return;
    firstRow.current?.querySelector<HTMLElement>("input")?.focus({ preventScroll: true });
    onFocusedFirst?.();
    // Only a new request counts.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [focusFirst]);
  return (
    <div ref={firstRow} tabIndex={-1} className="flex flex-col gap-1 outline-none" aria-busy={locked || undefined}>
      <div inert={readOnly || undefined} className="contents">
      {fixed === null ? null : (
        <>
          <TextRows rows={fixed.rows} />
          <FixedLine line={fixed.line} />
        </>
      )}
      <ProgramRows
        failureId={failureId}
        form={form}
        onForm={setForm}
        onListenPort={() => {}}
        onRefused={model.setRefused}
        remote
        frozen={fixed !== null}
        flagged={model.failedIssue}
        head={
          fixed !== null ? null : (
          <>
            <NameRow
              form={form}
              onForm={setForm}
              onRefused={model.setRefused}
              flagged={model.failedIssue}
              failureId={failureId}
            />
            <MachineKindRow form={form} onForm={setForm} />
          </>
          )
        }
        serial={
          <div className="flex items-start gap-1">
            <div className="w-[196px]">
              <InlinePickList
                label={`Controller: ${controllerValue(form)}`}
                className={`${TEXT_BUTTON} w-full justify-between`}
                rows={portRows(ports, form)}
                emptyNote={ports.length === 0 ? NO_PORTS : undefined}
                onOpen={model.detect}
                onPick={(id) => setForm(pickPort(form, id))}
              />
            </div>
            <SymbolButton
              name="Detect ports"
              enabled={!model.linkLost}
              cause={model.linkLost ? NOT_CONNECTED : null}
              busy={model.detecting}
              onPress={model.detect}
            >
              <RefreshCw {...GLYPH} />
            </SymbolButton>
          </div>
        }
      />
      </div>
      {fingerprint !== null ? <KeyLine fingerprint={fingerprint} /> : null}
      <Slot
        model={model}
        onDone={() => firstRow.current?.querySelector<HTMLElement>("input, button")?.focus({ preventScroll: true })}
        onOwnerRequired={() => testButton.current?.focus({ preventScroll: true })}
        onSettled={() => testButton.current?.focus({ preventScroll: true })}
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
