import { CircleAlert, KeyRound, PlugZap, Unlink } from "lucide-react";
import { type ReactNode, type RefObject, useEffect, useRef, useState, useSyncExternalStore } from "react";

import { ARMED_DESTRUCTIVE_BUTTON, GLYPH, ICON_BUTTON, SMALL } from "@/components/workbench/machineStyles";
import { SymbolButton } from "@/components/workbench/SymbolButton";
import { Tooltip } from "@/components/ui/tooltip";
import { ConnectorSetup } from "@/components/workbench/ConnectorSetup";
import { type ConnectorLinkModel, useConnectorLink } from "@/hooks/useConnectorLink";
import { useConnectorSetup } from "@/hooks/useConnectorSetup";
import { type Arrival, type PickRequest, usePickedTest } from "@/hooks/usePickedTest";
import { linkStore } from "@/hooks/useLinkEntry";
import { isThisComputer, kindOfFamily } from "@/lib/connectorLaunch";
import { useArm } from "@/hooks/useArm";
import { machinePickName } from "@/lib/machineRows";
import {
  type Line,
  codeComplete,
  controllerRows,
  fingerprintLines,
  pairRowShown,
  trustLabel,
  typedCode,
} from "@/lib/connectorText";
import { isTauri } from "@/platform/host";
import { type ConnectorRow, boundRoom, connectorsStore, inCloudGroup, pathOf } from "@/lib/cloudConnectors";
import { linkUsable } from "@/lib/cloudFooter";
import { connector_cloud_word } from "@/wasm-bindings/curvyo_editor_wasm.js";
import { FIELD_FRAME, FIELD_FRAME_LABEL, SECTION_HEADING } from "@/components/ui/looks";

interface Props {
  /** The chosen saved profile's id; `null` for the built-in profile or a profile not in the library. */
  profileId: string | null;
  address: string;
  /** The id of the "Only saved profiles have a connection." line, when it is shown. */
  reasonId?: string;
  /** The machine's name and family: a first setup presets the connector's name and Laser or Mill from them. */
  machine?: { name: string; family: string };
  /** The address of a picked "not set up yet" row, once: the group runs Test for it (`specs/crx6` criterion 24). */
  pick?: PickRequest | null;
  /** The group took the pick; the pane body forgets it. */
  onPickTaken?: () => void;
  /** The machine id the profile's record holds. */
  machineId?: string | null;
  /** The Machine pick when there is something to choose (`specs/0177` ux-notes 5). */
  machinePick?: ReactNode;
  /** No machine is bound: the machine's rows are absent. */
  unbound?: boolean;
  /** Another profile is on this connector too: no row forgets the pairing (criterion 40). */
  shared?: boolean;
}

/**
 * The Connector group of the Machine block (`specs/0064-machine-connector` UX notes §2 to §10;
 * `specs/0118` UX notes §9): test, pair and forget the connector, and what its controller
 * reported. The job buttons live in the Operations tab's Machine controls. Desktop only.
 */
export function ConnectorGroup(props: Props) {
  // A new profile or address starts from empty state.
  return <ConnectorGroupFor key={`${props.profileId ?? ""}|${props.address}`} {...props} />;
}

function ConnectorGroupFor({ profileId, address, reasonId, machine, pick, onPickTaken, machineId = null, machinePick, unbound = false, shared = false }: Props) {
  // A machine bound to a cloud connector reads it in the browser too (ux-notes 22.5).
  useSyncExternalStore(connectorsStore.subscribe, connectorsStore.get, connectorsStore.get);
  const room = profileId !== null && inCloudGroup() ? boundRoom(profileId) : "";
  const desktop = linkUsable(isTauri, room);
  const usable = desktop && profileId !== null;
  const model = useConnectorLink(profileId, address, usable);
  const ready = usable && address !== "";
  // After pairing the focus goes to Test connection (W11).
  const testButton = useRef<HTMLButtonElement | null>(null);
  // Where the focus goes once the pick's Test has answered: the form's Name or the Code field.
  const [arrival, setArrival] = useState<Arrival | null>(null);
  usePickedTest({ pick, onTaken: onPickTaken, address, usable, model, testButton, onArrive: setArrival });
  // A pick that is due takes the focus from Test connection, or from a row that left.
  useEffect(() => {
    if (!unbound) return;
    const active = document.activeElement;
    if (active === document.body || (active !== null && active === testButton.current)) {
      document.querySelector<HTMLElement>(`[data-pick-list="${machinePickName(profileId ?? "")}"]`)?.focus({ preventScroll: true });
    }
  }, [unbound, profileId]);
  return (
    <section aria-label="Connector" className="mt-1 flex flex-col gap-1">
      <div className="flex h-7 items-center justify-between">
        {/* The Connection group's heading level (UX review 2026-12 P3 29). */}
        <h4 className={SECTION_HEADING}>Connector</h4>
        {desktop ? (
          <SymbolButton
            name="Test connection"
            enabled={ready && model.busy === null}
            busy={model.busy === "test"}
            describedBy={usable ? undefined : reasonId}
            buttonRef={(node) => {
              testButton.current = node;
            }}
            onPress={model.test}
          >
            <PlugZap {...GLYPH} />
          </SymbolButton>
        ) : null}
      </div>
      {!desktop ? (
        <p className="text-xs text-[var(--panel-muted-fg)]">Needs the desktop app</p>
      ) : usable ? (
        <ConnectorBody
          model={model}
          address={address}
          testButton={testButton}
          profileId={profileId}
          machine={machine ?? { name: "", family: "" }}
          arrival={arrival}
          onArrived={() => setArrival(null)}
          room={room}
          machineId={machineId}
          machinePick={machinePick}
          unbound={unbound}
          shared={shared}
        />
      ) : null}
    </section>
  );
}

function ConnectorBody({
  model,
  address,
  testButton,
  profileId,
  machine,
  arrival,
  onArrived,
  room,
  machineId,
  machinePick,
  unbound,
  shared,
}: {
  shared: boolean;
  machineId: string | null;
  machinePick: ReactNode;
  unbound: boolean;
  model: ConnectorLinkModel;
  address: string;
  testButton: RefObject<HTMLButtonElement | null>;
  profileId: string;
  machine: { name: string; family: string };
  arrival: Arrival | null;
  onArrived: () => void;
  /** The cloud connector the machine is bound to (32 hex), empty when none. */
  room: string;
}) {
  // Where the focus goes when a button unmounts: the Code field after Forget.
  const [focusCode, setFocusCode] = useState(false);
  if (address === "") {
    return <p className="text-xs text-[var(--panel-muted-fg)]">No connector address</p>;
  }
  // Bound to a cloud connector by the pick: nothing was paired for this machine, so no Pair row,
  // no Forget pairing and no setup form (the binding ends by picking "By address", 22.5).
  const cloudOnly = address.startsWith("cloud:");
  const row = room === "" ? null : (connectorsStore.get().find((r) => r.room === room) ?? null);
  const path = room === "" ? null : pathOf(profileId);
  const showPair = !cloudOnly && pairRowShown({ paired: model.paired !== null, noStore: model.noStore, maintenance: model.maintenance });
  return (
    <>
      <LinkLine line={model.line} alert={model.alert} />
      {model.keyChanged ? (
        <KeyBlock rows={[["Stored key", model.keyChanged.stored], ["Presented key", model.keyChanged.presented]]} />
      ) : null}
      {cloudOnly ? (
        row ? <CloudTrustBlock row={row} path={path} /> : null
      ) : model.paired ? (
        <TrustBlock model={model} path={path} shared={shared} onForget={() => setFocusCode(true)} />
      ) : null}
      {showPair ? (
        <PairRow model={model} focusOnMount={focusCode || arrival === "code"} onPaired={() => testButton.current?.focus({ preventScroll: true })} />
      ) : null}
      {!cloudOnly && !isThisComputer(address) && (model.paired !== null || model.maintenance) ? (
        <SetupBlock
          model={model}
          address={address}
          testButton={testButton}
          profileId={profileId}
          machine={machine}
          focusFirst={arrival === "name"}
          onFocusedFirst={onArrived}
          machineId={machineId}
          machinePick={machinePick}
          unbound={unbound}
        />
      ) : null}
      {model.paired && !unbound ? <ControllerBlock model={model} /> : null}
    </>
  );
}

/** The setup form of a connector on another computer (`specs/crx6`): after the trust block, before
 * the Controller block; for a connector in maintenance mode right under the link line. */
function SetupBlock({
  model,
  address,
  testButton,
  profileId,
  machine,
  focusFirst,
  onFocusedFirst,
  machineId,
  machinePick,
  unbound,
}: {
  machineId: string | null;
  machinePick: ReactNode;
  unbound: boolean;
  model: ConnectorLinkModel;
  address: string;
  testButton: RefObject<HTMLButtonElement | null>;
  profileId: string;
  machine: { name: string; family: string };
  focusFirst: boolean;
  onFocusedFirst: () => void;
}) {
  const setup = useConnectorSetup({
    profileId,
    machineId,
    unbound,
    profileName: machine.name,
    address,
    paired: model.paired !== null,
    maintenance: model.paired === null ? model.maintenanceInfo : null,
    several: (linkStore.get(profileId).machines?.length ?? 0) > 1,
    state: model.status?.state ?? null,
    linkLost: model.lost,
    tested: model.tested,
    kind: kindOfFamily(machine.family),
    onConfigured: () => {
      // The first setup made this app the owner: the pairing and the link are read again, and the
      // focus goes to Test connection, as after a pairing (UX notes section 4).
      void linkStore.reread(profileId, address).then(() => {
        model.test();
        testButton.current?.focus({ preventScroll: true });
      });
    },
  });
  return (
    <ConnectorSetup
      model={setup}
      pick={machinePick}
      unbound={unbound}
      fingerprint={model.paired === null ? (model.maintenanceInfo?.fingerprint ?? null) : null}
      fallback={() => testButton.current?.focus({ preventScroll: true })}
      focusFirst={focusFirst}
      onFocusedFirst={onFocusedFirst}
    />
  );
}

function LinkLine({ line, alert }: { line: Line | null; alert: string }) {
  return (
    <>
      <p
        role="status"
        className={`flex items-start gap-1 text-xs [overflow-wrap:anywhere] ${line?.failure ? "text-[var(--destructive)]" : "text-[var(--toolbar-icon)]"} ${line === null ? "-mb-1" : ""}`}
      >
        {line?.failure ? <CircleAlert {...SMALL} className="mt-0.5 shrink-0" /> : null}
        <span className={line?.text === "Testing" || line?.text === "Pairing" ? "text-[var(--panel-muted-fg)]" : ""}>
          {line?.text}
        </span>
      </p>
      <p role="alert" className="sr-only">
        {alert}
      </p>
    </>
  );
}

function KeyBlock({ rows }: { rows: [string, string][] }) {
  return (
    <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
      {rows.map(([label, fingerprint]) => (
        <KeyRow key={label} label={label} fingerprint={fingerprint} />
      ))}
    </dl>
  );
}

function KeyRow({ label, fingerprint, children }: { label: string; fingerprint: string; children?: ReactNode }) {
  const [first, second] = fingerprintLines(fingerprint);
  return (
    <>
      <dt className="text-[var(--panel-muted-fg)]">{label}</dt>
      <dd className="m-0 flex items-start justify-between gap-1 text-[var(--toolbar-icon)]">
        <span className="select-text font-mono tabular-nums">
          {first}
          <br />
          {second}
        </span>
        {children}
      </dd>
    </>
  );
}

/** The Path row (ux-notes 22.5): "Through the cloud" / "On the local network". */
function PathRow({ path }: { path: "cloud" | "lan" | null }) {
  if (path === null) return null;
  return (
    <>
      <dt className="text-[var(--panel-muted-fg)]">{connector_cloud_word("label-path")}</dt>
      <dd className="m-0 whitespace-nowrap text-[var(--toolbar-icon)]">{connector_cloud_word(path === "cloud" ? "path-cloud" : "path-lan")}</dd>
    </>
  );
}

/** The trust block of a machine bound to a cloud connector (ux-notes 22.5): Connector, Belongs
 * to, This app, Path, Key; no Forget pairing. */
function CloudTrustBlock({ row, path }: { row: ConnectorRow; path: "cloud" | "lan" | null }) {
  const W = connector_cloud_word;
  return (
    <dl aria-label={row.label} className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
      <dt className="text-[var(--panel-muted-fg)]">{W("label-connector")}</dt>
      <dd className="m-0 min-w-0 truncate text-[var(--toolbar-icon)]" title={row.label}>
        {row.label}
      </dd>
      {row.owner ? (
        <>
          <dt className="text-[var(--panel-muted-fg)]">{W("label-belongs-to")}</dt>
          <dd className="m-0 min-w-0 truncate text-[var(--toolbar-icon)]" title={row.owner}>
            {row.owner}
          </dd>
        </>
      ) : null}
      {row.role ? (
        <>
          <dt className="text-[var(--panel-muted-fg)]">{W("label-this-app")}</dt>
          <dd className="m-0 whitespace-nowrap text-[var(--toolbar-icon)]">{W(row.role === "Owner" ? "role-owner" : "role-member")}</dd>
        </>
      ) : null}
      <PathRow path={path} />
      {row.fingerprint ? <KeyRow label={W("label-key")} fingerprint={row.fingerprint} /> : null}
    </dl>
  );
}

function TrustBlock({ model, path, shared, onForget }: { model: ConnectorLinkModel; path: "cloud" | "lan" | null; shared: boolean; onForget: () => void }) {
  const arm = useArm("forget-connector");
  const paired = model.paired;
  if (paired === null) return null;
  const name = arm.armed ? "Forget pairing. A new code is needed." : "Forget pairing";
  return (
    <dl
      aria-label={trustLabel(paired, model.session)}
      className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs"
      {...arm.zone}
    >
      <dt className="self-center text-[var(--panel-muted-fg)]">Paired with</dt>
      <dd className="m-0 flex items-center justify-between gap-1">
        <span className="min-w-0 truncate text-[var(--toolbar-icon)]" title={paired.connectorName}>
          {paired.connectorName}
        </span>
        {/* This computer's connector is the app's own: no row forgets its pairing (`specs/crx6`). */}
        {paired.thisComputer || shared ? null : (
        <Tooltip side="left" content={name}>
          <button
            type="button"
            aria-label={name}
            {...arm.control}
            className={arm.armed ? ARMED_DESTRUCTIVE_BUTTON : ICON_BUTTON}
            onClick={() =>
              arm.press(() => {
                onForget();
                model.forget();
                return "";
              })
            }
          >
            <Unlink {...GLYPH} />
          </button>
        </Tooltip>
        )}
      </dd>
      {model.session?.ownerLabel ? (
        <>
          <dt className="text-[var(--panel-muted-fg)]">Belongs to</dt>
          <dd className="m-0 min-w-0 truncate text-[var(--toolbar-icon)]" title={model.session.ownerLabel}>
            {model.session.ownerLabel}
          </dd>
        </>
      ) : null}
      {model.session ? (
        <>
          <dt className="text-[var(--panel-muted-fg)]">This app</dt>
          <dd className="m-0 whitespace-nowrap text-[var(--toolbar-icon)]">{model.session.role}</dd>
        </>
      ) : null}
      {/* A machine bound by address whose connector is also enrolled gains the Path row. */}
      <PathRow path={path} />
      <KeyRow label="Key" fingerprint={paired.fingerprint} />
    </dl>
  );
}

function PairRow({ model, focusOnMount, onPaired }: { model: ConnectorLinkModel; focusOnMount: boolean; onPaired: () => void }) {
  const [code, setCode] = useState("");
  const field = useRef<HTMLInputElement>(null);
  const pairing = model.busy === "pair";
  const enabled = codeComplete(code) && model.busy === null;
  useEffect(() => {
    if (focusOnMount) field.current?.focus();
  }, [focusOnMount]);
  const press = async () => {
    if (!enabled) return;
    const ok = await model.pair(code);
    if (ok) {
      onPaired();
      setCode("");
    } else {
      field.current?.focus();
      field.current?.select();
    }
  };
  return (
    <div className="flex items-center gap-1">
      <label className={`${FIELD_FRAME} w-[212px]`}>
        <span className={FIELD_FRAME_LABEL}>Code</span>
        <input
          ref={field}
          aria-label="Code"
          autoCapitalize="characters"
          autoComplete="off"
          spellCheck={false}
          readOnly={pairing}
          value={code}
          onChange={(event) => setCode(typedCode(event.target.value))}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              void press();
            } else if (event.key === "Escape") {
              event.preventDefault();
              setCode("");
            }
          }}
          className="min-w-0 flex-1 bg-transparent text-right font-mono text-sm outline-none"
        />
      </label>
      <SymbolButton name="Pair" enabled={enabled} busy={pairing} onPress={() => void press()}>
        <KeyRound {...GLYPH} />
      </SymbolButton>
    </div>
  );
}

/** The Controller block (`specs/0127` UX notes section 2): what the connector's controller
 * reported; text only, no control. Without a controller one "Controller" row names why
 * (`specs/0118` W10); the settings warnings sit in the Machine controls footer (W9). */
function ControllerBlock({ model }: { model: ConnectorLinkModel }) {
  const status = model.status;
  if (status === null) return null;
  if (status.state.name === "NoController") {
    const failure = status.detail !== null && status.detail !== undefined && status.detail !== "";
    return (
      <div role="group" aria-label="Controller" className="mt-1 flex flex-col gap-1">
        <dl className="grid select-text grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
          <dt className="text-[var(--panel-muted-fg)]">Controller</dt>
          <dd
            role="status"
            className={`m-0 [overflow-wrap:anywhere] ${failure ? "text-[var(--destructive)]" : "text-[var(--toolbar-icon)]"}`}
          >
            {failure ? status.detail : "No controller"}
          </dd>
        </dl>
      </div>
    );
  }
  const info = model.controller;
  if (info === null) return null;
  const rows = controllerRows(info, status);
  return (
    <div role="group" aria-label="Controller" className="mt-1 flex flex-col gap-1">
      <dl className="grid select-text grid-cols-[80px_minmax(0,1fr)] gap-x-1 gap-y-1 text-xs">
        {rows.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-[var(--panel-muted-fg)]">{label}</dt>
            <dd aria-live="off" className="m-0 tabular-nums text-[var(--toolbar-icon)] [overflow-wrap:anywhere]">
              {value}
            </dd>
          </div>
        ))}
      </dl>
    </div>
  );
}
