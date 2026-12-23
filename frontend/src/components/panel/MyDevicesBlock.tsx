// The Share tab's My devices block (`specs/0096-own-devices-sync` ux-notes 2 to 9): the rows,
// and where the decision rows, the workspace pick, the pairing and backup blocks go.

import { Check, ChevronDown, ChevronRight, Globe, LogOut, Monitor, MonitorSmartphone, Unlink } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { ARMED, ArmLines, BUTTON, MUTED, OUTLINE } from "@/components/panel/devicesUi";
import { useArm } from "@/hooks/useArm";
import { EntryField } from "@/components/panel/EntryField";
import { DecisionRow, PickWorkspaces } from "@/components/panel/DeviceChoices";
import { CloudLineView } from "@/components/panel/CloudOriginParts";
import { BackupLines, KeyBackupRow, PlainRestoreForm } from "@/components/panel/KeyBackupBlock";
import { KeepRecentToggle } from "@/components/panel/CloudRecent";
import { RecoveryCodeButton, RecoveryCodeForm, RecoveryCodeRows } from "@/components/panel/RecoveryCodeBlock";
import { PartlyArrived, RestoreFormView, RestoreOpener } from "@/components/panel/RestoreForm";
import { OpenerBlock } from "@/components/panel/PairingBlocks";
import { PlainAddressNotice } from "@/components/panel/PlainAddressNotice";
import type { DevicesApi, DeviceRow } from "@/hooks/useDevices";
import { addressTexts } from "@/hooks/useAddressChange";
import {
  type FocusSpot,
  addFocusTarget,
  focusAfterCodeOnlyForm,
  focusAfterDeletedAlert,
  focusAfterForm,
  focusAfterLeave,
  ownRowFocus,
  ownRowTarget,
  recoveryFocusStep,
} from "@/lib/changeFocus";
import { leaveRoute } from "@/lib/leaveRoute";
import { deviceRowsShown, groupDrawn, quietNotConnected, restoreOpenerHidden, uniqueKeys } from "@/lib/restoreSteps";
import { groupActs, reasonWithSession, restoreOpenerReason } from "@/lib/recoveryCode";
import { focusSoon } from "@/lib/focusSoon";
import { noGroupReason } from "@/lib/startHere";
import type { CloudLine } from "@/lib/cloudLine";
import { type KeyBackupApi, useKeyBackup } from "@/hooks/useKeyBackup";
import { wasmLoaded } from "@/lib/editorSession";
import { onOtherSite } from "@/lib/cloudAccess";
import {
  cloud_login_required_other_site,
  devices_browser_text,
  devices_removed_alert,
  devices_text,
  group_deleted_alert,
  key_backup_text,
  library_word,
  membership_word,
  recovery_code_text,
  server_shown,
  sharing_word,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { Button } from "@/components/ui/button";
import { SECTION_HEADING } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { AccessAlert, GraceLine, SignInAgainButton } from "@/components/panel/CloudAccessLines";
import { AlertLine } from "@/components/ui/notice";
import { isTauri } from "@/platform/host";
import { accessAlertQuiet, accessAlertShown } from "@/lib/pairingEnd";

interface MyDevicesBlockProps {
  devices: DevicesApi;
  /** The tab's server address (the Server field). */
  server: string;
  /** The frozen-room warning of the open synced workspace, appended to the pairing's
   * workspace choice (`specs/0097` ux-notes 3.2), or empty. */
  frozenWarning?: string;
  /** Why pairing is unavailable ("Set a server address.", ...), or empty. */
  reason: string;
  /** After Enter or Escape in the rename field: the keyboard goes back to the canvas. */
  onReturnFocus: () => void;
  /** On a cloud's origin where nothing of the cloud can work: the line that takes the place of
   * Add device and Restore with passkey (`specs/yccg-cloud/ux-notes.md` 5.2, 5.3). */
  cloudLine?: CloudLine | null;
  /** The page's passkey backup, when the Share tab owns it (the Restore form uses it too). */
  backup?: KeyBackupApi;
  /** Where Restore my devices is offered (`specs/yccg-cloud` ux-notes 17.1): the Account block's row
   * or here; `none` on a desktop. */
  restoreWhere?: "account" | "devices" | "none";
  /** A required cloud after the grace and no session on this device: Make is greyed (17.3). */
  sessionNeeded?: boolean;
  /** "Press Start in this browser ..." or "Press Restore my devices ..." while the Account block
   * shows that control, else `""`: Add device's greyed reason (ux-notes 19.1). */
  startFirst?: string;
  /** Leave my devices' accessible description, set after a lost founding (17.7), else empty. */
  leaveDescription?: string;
  /** A page on another site than the cloud's (the Pages demo, criterion 59 d): it cannot sign in. */
  otherSite?: boolean;
}

const GLYPH = { size: 16, strokeWidth: 1.5, absoluteStrokeWidth: true, "aria-hidden": true } as const;
/** The controls a focus may land on: enabled buttons and fields. */
const ENABLED_CONTROL = 'button:not([aria-disabled="true"]):not([disabled]), input:not([disabled])';

/** The row's state word as one polite status that is always there, empty without a word, so a
 * re-check that blanks the word for one render does not remove the node and announce it again (S6). */
export function DeviceStateLine({ word }: { word: string }) {
  return (
    <p role="status" aria-live="polite" className={`${MUTED} pl-12`}>
      {word}
    </p>
  );
}

/** One device's row (ux-notes 2.1): name (F2 renames the own one), fingerprint, last seen or its
 * sync state, the detail lines per synced workspace behind a disclosure, and Remove or Leave. */
function DeviceRowView({
  row,
  devices,
  backup,
  onRemoved,
  onReturnFocus,
  removable,
  leaveDescription,
}: {
  row: DeviceRow;
  devices: DevicesApi;
  backup: KeyBackupApi;
  /** Remove is offered (not on a deleted group, `groupActs`). Leave stays. */
  removable: boolean;
  leaveDescription: string;
  /** A Remove went through: the block moves the focus on. */
  onRemoved: (member: string) => void;
  onReturnFocus: () => void;
}) {
  const arm = useArm(`device:${row.member || "own"}`);
  const [open, setOpen] = useState(false);
  const [renaming, setRenaming] = useState(false);
  const action = useRef<HTMLButtonElement>(null);
  const first = useRef<HTMLButtonElement | null>(null);
  const returnTo = useRef<"action" | "first" | null>(null);
  useEffect(() => {
    if (!renaming && returnTo.current) {
      (returnTo.current === "action" ? action.current : (first.current ?? action.current))?.focus();
      returnTo.current = null;
    }
  });
  const details = row.details ?? [];
  const name = renaming ? (
    <EntryField
      label="Device name"
      shown={row.label}
      mixed={false}
      width={180}
      align="left"
      autoFocus
      messages={{ empty: "Enter a name.", long: "Use at most 24 characters." }}
      onSubmit={(text) => {
        if (text.trim() === row.label) {
          return "unchanged";
        }
        const refusal = devices.setDeviceName(text);
        return refusal === "" ? "committed" : refusal === "Enter a name." ? "invalid:empty" : "invalid:long";
      }}
      onClose={() => {
        returnTo.current = "first";
        setRenaming(false);
      }}
      onReturnFocus={onReturnFocus}
    />
  ) : (
    <p
      className="truncate text-sm text-[var(--toolbar-icon)] outline-none"
      title={row.label}
      tabIndex={row.own && details.length === 0 ? -1 : undefined}
      data-own-name={row.own && details.length === 0 ? "" : undefined}
      onDoubleClick={() => setRenaming(row.own)}
    >
      {row.label}
      {row.own ? (
        <>
          {" "}
          <span className={MUTED}>{membership_word("this-device")}</span>
        </>
      ) : null}
    </p>
  );
  const text = (
    <div className="flex min-w-0 flex-1 flex-col text-left">
      {name}
      {row.fingerprint ? <p className="font-mono text-xs text-[var(--panel-muted-fg)]">{row.fingerprint}</p> : null}
    </div>
  );
  const Glyph = row.browser || (row.own && devices.browser) ? Globe : Monitor;
  const lines = row.own ? devices.browserLines : [];
  return (
    <li
      className={`flex flex-col ${row.fingerprint ? "min-h-[56px] pointer-coarse:min-h-[60px]" : ""}`}
      aria-busy={row.removing || undefined}
      onKeyDown={(event) => {
        if (event.key === "F2" && row.own && !renaming) {
          event.preventDefault();
          setRenaming(true);
        }
      }}
    >
      <div className="flex min-h-[40px] items-center gap-2 py-1">
        {details.length > 0 && !renaming ? (
          <button
            ref={first}
            type="button"
            data-row-first={row.own ? "own" : row.member}
            aria-expanded={open}
            className="flex min-w-0 flex-1 items-center gap-2 rounded-[5px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
            onClick={() => setOpen(!open)}
          >
            {open ? (
              <ChevronDown {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
            ) : (
              <ChevronRight {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
            )}
            <Glyph {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
            {text}
          </button>
        ) : (
          <>
            <span aria-hidden className="w-4 shrink-0" />
            <Glyph {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
            {text}
          </>
        )}
        {row.removing || (!row.own && !removable) ? (
          <span aria-hidden className="w-7 shrink-0" />
        ) : (
          <span {...arm.zone} className="flex">
            <Tooltip side="left" content={devices.tabReason || (row.own ? "Leave my devices" : "Remove")}>
              <button
                {...arm.control}
                ref={action}
                type="button"
                aria-disabled={devices.tabReason !== "" || undefined}
                data-row-first={details.length > 0 ? undefined : row.own ? "own" : row.member}
                data-leave-own={row.own ? "" : undefined}
                aria-label={row.own ? "Leave my devices" : `Remove ${row.label}`}
                aria-description={devices.tabReason || (row.own && leaveDescription !== "" ? leaveDescription : undefined)}
                className={`${BUTTON} w-7 ${arm.armed ? ARMED : `${OUTLINE} border-transparent`}`}
                onClick={() =>
                  // The tab without the device lock changes nothing of the group (N27).
                  devices.tabReason === "" &&
                  arm.press(() => {
                    if (
                      row.own &&
                      devices.recovery &&
                      leaveRoute({ deleted: devices.view?.deleted === true, removed: devices.view?.removed === true, recoveryRows: devices.recovery.rows.length }) ===
                        "recovery-first"
                    ) {
                      // The last device takes the recovery code out first; the device leaves only
                      // when that went through (ux-notes 17.3). A deleted group has no room to tell:
                      // it leaves at once, below (pass 5, M2).
                      void devices.recovery.removeBeforeLeave().then((refused) => {
                        if (refused === "" && devices.leave() === "") {
                          backup.forget();
                        }
                      });
                      return "";
                    }
                    const refusal = row.own ? devices.leave() : devices.remove(row.member);
                    if (refusal === "") {
                      if (row.own) {
                        // A passkey backup of a device that left is deleted (ADR 0040 decision 13).
                        backup.forget();
                      } else {
                        onRemoved(row.member);
                      }
                    }
                    return refusal;
                  })
                }
              >
                {row.own ? <LogOut {...GLYPH} /> : <Unlink {...GLYPH} />}
              </button>
            </Tooltip>
          </span>
        )}
      </div>
      <DeviceStateLine word={row.seen} />
      {lines.map((line, i) => (
        <p key={uniqueKeys(lines)[i]} className={`${MUTED} pl-12`}>
          {line}
        </p>
      ))}
      {open && details.length > 0 ? (
        <ul aria-label={`Workspaces of ${row.label}`} className="flex flex-col pl-6">
          {details.map((detail, i) => (
            <li key={uniqueKeys(details.map((d) => d.name))[i]} className="flex h-6 items-center justify-between gap-2">
              <span className="truncate text-sm text-[var(--toolbar-icon)]" title={detail.name}>
                {detail.name}
              </span>
              <span role="status" aria-live="polite" className={`${MUTED} shrink-0`}>
                {detail.state}
              </span>
            </li>
          ))}
        </ul>
      ) : null}
      <ArmLines arm={arm} />
      {row.own && devices.recovery?.leaveAlert ? <AlertLine>{devices.recovery.leaveAlert}</AlertLine> : null}
    </li>
  );
}

/**
 * The Share tab's My devices block (`specs/0096-own-devices-sync` ux-notes section 2): the
 * removed alert, the device list, the one-device warning, and Add device with its pairing block
 * (a new device joins by the Join field, `specs/0105` criterion 16).
 */
export function MyDevicesBlock({
  devices: given,
  server,
  reason,
  onReturnFocus,
  frozenWarning = "",
  cloudLine = null,
  backup: lifted,
  restoreWhere = "devices",
  startFirst = "",
  leaveDescription = "",
  sessionNeeded = false,
  otherSite = false,
}: MyDevicesBlockProps) {
  const ownBackup = useKeyBackup(lifted ? undefined : given);
  const backup = lifted ?? ownBackup;
  const recoveryReasonId = useId();
  // A passkey backup is a state of the own row (ADR 0040 decision 13).
  const withBackup = backup.backedUp ? { ...given, browserLines: [key_backup_text("backed-up"), ...given.browserLines] } : given;
  // The session rule of 17.3 belongs to the Account block's facts, which only the Share tab has.
  // The tab without the device lock makes no code: its reason is the other-tab sentence (N27).
  const makeReason = given.tabReason || reasonWithSession(
    given.recovery?.reason ?? "",
    { plainGroup: given.address.groupPlain !== "", needed: sessionNeeded },
    wasmLoaded() ? recovery_code_text("sign-in") : "",
  );
  const devices =
    !given.recovery || makeReason === given.recovery.reason
      ? withBackup
      : { ...withBackup, recovery: { ...given.recovery, reason: makeReason, open: () => false } };
  const { view, pairing } = devices;
  // The group that just joined has not connected yet: its "Not connected." is not said for that
  // moment (b4a UX review 3, N6).
  const quietReason = quietNotConnected(
    devices.recovery?.reason ?? "",
    wasmLoaded() ? recovery_code_text("not-connected") : "",
    (devices.restore?.joinedStatus ?? "") !== "",
  );
  const block = useRef<HTMLElement>(null);
  /** The founding of a new group hides this block (`ShareTab`): nothing in it takes the focus then. */
  const held = () => block.current?.closest("[data-held]") != null;
  const addButton = useRef<HTMLButtonElement>(null);
  /** Where the focus goes after the next render: a row (member, "own"), or a button. */
  const focusNext = useRef<string | null>(null);
  /** The own row's focus target after a restore or pairing: its details button, else its name. */
  const ownTarget = (): HTMLElement | null => {
    const details = block.current?.querySelector<HTMLElement>('[data-row-first="own"][aria-expanded]') ?? null;
    const name = block.current?.querySelector<HTMLElement>("[data-own-name]") ?? null;
    const kind = ownRowTarget({ details: details !== null, name: name !== null });
    return kind === "details" ? details : kind === "name" ? name : null;
  };

  const reasonId = useId();
  // A restore attached the group but it is not online and stored yet: the browser does not look
  // joined (no own row, no passkey backup, no Leave) and the form keeps its line (pass 5, M1).
  const joining = devices.joining === true;
  const paired = groupDrawn(view, joining) && view !== null;
  // A deleted group keeps its alert only: no recovery code, no passkey (the same rule as the Link row).
  const offered = groupActs(view);
  const acts = offered.own && !joining;
  // A group on a stored plain address is never dialled: what would use it is greyed with R1.
  const plainReason = devices.address.groupPlain !== "" ? addressTexts().useWss : "";
  // The other-tab reason first, also before "Enter a name.": it holds whatever is typed (UX review b4b pass 8, M1).
  const joinReason = devices.tabReason || reason || devices.pairReason || plainReason;
  // A browser joins a group; it starts one only in the Account block (ADR 0040 notes).
  // The browser reason first: it holds in every case, so a typed name cannot swap it (17.7).
  const addReason = devices.browser && !paired ? noGroupReason(startFirst !== "", startFirst, devices_browser_text("cannot-start")) : joinReason;
  const rows: DeviceRow[] = deviceRowsShown(view, paired, { member: "", label: devices.deviceName, fingerprint: "", own: true, seen: "" });
  const openerBlock = pairing?.opener ? pairing.view : null;
  // The device just paired by this one, whose workspaces are chosen now (ux-notes 3.1).
  const picking = devices.justPaired;

  // Focus rules (ux-notes 10): a closed pairing block returns to the button that opened it; the
  // new device's first row after its pairing; after a Remove the next row, else the previous,
  // else Add device.
  const opened = openerBlock !== null || picking !== "" ? "add" : "";
  const wasOpen = useRef(opened);
  /** When a restore or pairing made this device a member and its own row has not settled (0 when none). */
  const ownRowSince = useRef(0);
  const wasPaired = useRef(paired);
  // A change of address that went through takes its notice away: the focus goes to the own row's
  // details button, else to Add device (the rule after a Remove).
  const changing = devices.address.form !== null;
  const wasChanging = useRef(changing);
  const stillPlain = devices.address.groupPlain !== "" || devices.address.workspacePlain !== "";
  useEffect(() => {
    if (focusAfterForm(wasChanging.current, changing, stillPlain) === "own-row") {
      focusNext.current = "row:own";
    }
    wasChanging.current = changing;
  });
  // OK on the deleted alert: the alert and its button are gone, so the focus goes to Add device.
  const deletedShown = view?.deleted === true;
  const wasDeleted = useRef(deletedShown);
  useEffect(() => {
    if (focusAfterDeletedAlert(wasDeleted.current, deletedShown) === "add") {
      focusNext.current = "add";
    }
    wasDeleted.current = deletedShown;
  });
  // "Use the recovery code" closed by a restore: the browser is a member already, so the own row
  // takes the focus here (b4a UX review 3, N1). After Leave the focus goes to Add device (N4).
  const codeOnlyOpen = devices.restore?.form?.codeOnly === true;
  const wasCodeOnly = useRef(codeOnlyOpen);
  const restoreRunning = devices.restore?.running === true;
  useEffect(() => {
    if (focusAfterCodeOnlyForm(wasCodeOnly.current, codeOnlyOpen, restoreRunning) === "own-row") {
      focusNext.current = "own:restored";
      ownRowSince.current = Date.now();
    }
    wasCodeOnly.current = codeOnlyOpen;
  });
  useEffect(() => {
    // A restore whose join failed drops the group it attached: the form's outcome line takes the
    // focus, not Add device (b4b pass 4, M1).
    if (focusAfterLeave(wasPaired.current, paired, view?.removed === true) === "add" && !devices.restore?.form) {
      focusNext.current = "add";
    }
  });
  useEffect(() => {
    if (wasOpen.current !== "" && opened === "") {
      focusNext.current = wasOpen.current;
    }
    // A device that just joined my devices by the Join field, a code or a passkey: its own row,
    // and again whenever the row is rebuilt under the page's focus (`ownRowFocus`).
    if (paired && !wasPaired.current) {
      focusNext.current = "own:restored";
      ownRowSince.current = Date.now();
    }
    wasOpen.current = opened;
    wasPaired.current = paired;
    const target = focusNext.current;
    if (target === null) {
      return;
    }
    focusNext.current = null;
    if (held()) {
      // Hidden while the new group is founded: its focus is the founding's, given once at its end.
      ownRowSince.current = 0;
      return;
    }
    const row =
      target === "own:restored"
        ? ownTarget()
        : target.startsWith("row:")
          ? block.current?.querySelector<HTMLElement>(`[data-row-first="${target.slice(4)}"]`)
          : null;
    if (row) {
      row.focus();
      return;
    }
    // Add device, or what is enabled when it is greyed or not drawn (b4b pass 4, minor 4).
    const enabled = block.current?.querySelector<HTMLElement>(ENABLED_CONTROL) ?? null;
    const spot = addFocusTarget(addButton.current !== null && addReason === "", enabled !== null);
    const heading = block.current?.querySelector<HTMLElement>("[data-devices-heading]") ?? null;
    (spot === "add" ? addButton.current : spot === "first-enabled" ? enabled : heading)?.focus();
  });
  // The own row is rebuilt when its member and then its workspace lines arrive: after a restore
  // the focus is given again while it is on the page (b4a UX review 2, M1).
  useEffect(() => {
    if (ownRowSince.current === 0) {
      return;
    }
    if (held()) {
      ownRowSince.current = 0;
      return;
    }
    const target = ownTarget();
    const at = document.activeElement;
    const active: FocusSpot =
      !at || at === document.body ? "body" : target?.closest("li")?.contains(at) ? "own-row" : "other";
    const step = ownRowFocus({
      pending: true,
      active,
      targetExists: target !== null,
      targetIsActive: target !== null && target === at,
      targetIsDetails: target?.hasAttribute("aria-expanded") === true,
      elapsedMs: Date.now() - ownRowSince.current,
    });
    if (step.focus) {
      target?.focus();
    }
    if (!step.pending) {
      ownRowSince.current = 0;
    }
  });
  // The recovery code's form closed or a Remove took the code out: focus on Make / New
  // recovery code (ux-notes 17.2, 17.3).
  const recoveryNow = {
    open: devices.recovery?.form != null,
    removing: devices.recovery?.removing === true,
    leaving: devices.recovery?.leaving === true,
    rows: devices.recovery?.rows.length ?? 0,
    refused: (devices.recovery?.alert ?? "") !== "",
  };
  const wasRecovery = useRef({ ...recoveryNow, pending: false });
  useEffect(() => {
    const step = recoveryFocusStep(wasRecovery.current, recoveryNow);
    if (step.focus) {
      focusSoon("[data-recovery-open]");
    }
    wasRecovery.current = { ...recoveryNow, pending: step.pending };
  });
  const removed = (member: string) => {
    const index = rows.findIndex((r) => r.member === member);
    const next = rows[index + 1] ?? rows[index - 1];
    focusNext.current = next ? `row:${next.own ? "own" : next.member}` : "add";
  };

  return (
    <section
      ref={block}
      aria-label="My devices"
      // The last block when the cloud line stands (Join is absent): no divider under it.
      className={
        cloudLine
          ? "flex flex-col gap-2"
          : "flex flex-col gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pb-3"
      }
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className={`${SECTION_HEADING} outline-none`} data-devices-heading="" tabIndex={-1}>
          My devices
        </p>
        <span className={MUTED}>{paired ? view.count : devices_text("only-this-device")}</span>
      </div>
      {view?.removed ? (
        <div className="flex flex-col gap-2">
          <AlertLine>
            {devices_removed_alert()}
          </AlertLine>
          <Button icon={Check} className="min-w-[60px]"
            onClick={() => {
              devices.dismissRemoved();
            }}
          >
            OK
          </Button>
        </div>
      ) : null}
      {view?.deleted ? (
        <div className="flex flex-col gap-2">
          <AlertLine>{group_deleted_alert(isTauri)}</AlertLine>
          <Button icon={Check} className="min-w-[60px]" onClick={devices.dismissDeleted}>
            OK
          </Button>
        </div>
      ) : null}
      <ul aria-label="My devices" className="flex flex-col">
        {rows.map((row) =>
          paired ? (
            <DeviceRowView
              key={row.member || "own"}
              row={row}
              devices={devices}
              backup={backup}
              onRemoved={removed}
              onReturnFocus={onReturnFocus}
              removable={offered.remove}
              leaveDescription={leaveDescription}
            />
          ) : (
            <li key="own" className="flex min-h-[40px] items-center gap-2 py-1">
              <span aria-hidden className="w-4 shrink-0" />
              {devices.browser ? (
                <Globe {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
              ) : (
                <Monitor {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
              )}
              <p className="truncate text-sm text-[var(--toolbar-icon)]">
                {row.label} <span className={MUTED}>{membership_word("this-device")}</span>
              </p>
            </li>
          ),
        )}
      </ul>
      {paired && devices.recovery ? <RecoveryCodeRows recovery={devices.recovery} removable={offered.remove} /> : null}
      {paired && !view.removed && view.keepRecent !== undefined && devices.cloud.server !== "" ? (
        // "Keep a recent list" (`specs/yccg-cloud` c3, ux-notes 21.5): the group's one switch.
        <KeepRecentToggle
          on={view.keepRecent}
          greyed={devices.tabReason}
          onChange={(on) => {
            devices.cloud.group()?.set_keep_recent(on, Date.now());
          }}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
      {devices.restore?.joinedStatus ? (
        <span role="status" aria-live="polite" className="sr-only">
          {devices.restore.joinedStatus}
        </span>
      ) : null}
      {paired && devices.restore ? <PartlyArrived restore={devices.restore} /> : null}
      {paired && devices.restore?.form?.codeOnly ? (
        <RestoreFormView restore={devices.restore} backup={backup} server={server} joinFocus={() => undefined} />
      ) : null}
      {devices.address.groupPlain !== "" ? (
        <PlainAddressNotice scope="group" address={devices.address} shown={devices.address.groupPlain} />
      ) : null}
      {paired && view.renewal ? (
        <p role="status" className={MUTED}>
          {view.renewal}
        </p>
      ) : null}
      {paired
        ? (view.alerts ?? []).map((alert, i, all) => (
            <AlertLine key={uniqueKeys(all)[i]}>
              {alert}
            </AlertLine>
          ))
        : null}
      {view ? (
        <>
          <AccessAlert
            access={
              accessAlertShown(openerBlock)
                ? onOtherSite(view.access, otherSite, wasmLoaded() ? cloud_login_required_other_site(server_shown(server)) : "")
                : null
            }
            scope="group"
            quiet={accessAlertQuiet(openerBlock)}
          />
          {view.access?.signInAgain && !otherSite && devices.signInAgain ? <SignInAgainButton onPress={devices.signInAgain} /> : null}
          {view.access === null || view.access === undefined ? (
            <GraceLine grace={view.grace} text={view.grace?.line ?? ""} />
          ) : null}
        </>
      ) : null}
      {paired
        ? devices.decisions.map((decision) => (
            <DecisionRow key={decision.id} devices={devices} id={decision.id} name={decision.name} text={decision.text} />
          ))
        : null}
      {devices.syncProgress ? (
        <p role="status" className={MUTED}>
          {devices.syncProgress}
        </p>
      ) : null}
      {paired
        ? devices.syncAlerts.map((alert, i, all) => (
            <AlertLine key={uniqueKeys(all)[i]}>
              {alert}
            </AlertLine>
          ))
        : null}
      {acts && devices.browser && !openerBlock ? (
        <KeyBackupRow backup={backup} plainReason={devices.tabReason || plainReason} reasonId={reasonId} />
      ) : null}
      {/* One code form in the page: none here while the Account block offers it (ux-notes 19.4). */}
      {acts && devices.recovery && devices.recovery.form?.where !== "account" && !openerBlock && picking === "" && !cloudLine ? (
        devices.recovery.form ? (
          <RecoveryCodeForm recovery={devices.recovery} />
        ) : (
          <div className="flex flex-col gap-1">
            <Tooltip side="top" content={devices.recovery.reason}>
              <span className="flex">
                <RecoveryCodeButton recovery={devices.recovery} reasonId={recoveryReasonId} />
              </span>
            </Tooltip>
            {devices.recovery.reason && !quietReason ? (
              <span id={recoveryReasonId} className="sr-only">
                {devices.recovery.reason}
              </span>
            ) : null}
          </div>
        )
      ) : null}
      {cloudLine ? (
        // Nothing of the cloud works from this page: the one line instead of Add device and
        // Restore with passkey (`specs/yccg-cloud/ux-notes.md` 5.2, 5.3).
        <CloudLineView line={cloudLine} />
      ) : openerBlock ? (
        <OpenerBlock devices={devices} view={openerBlock} server={server} />
      ) : picking !== "" ? (
        <PickWorkspaces
          label={picking}
          frozenWarning={frozenWarning}
          offered={devices.offered}
          synced={view ? view.workspaces.filter((w) => w.on).map((w) => w.id) : []}
          libraryConfirm={devices.library.askFirstSync ? library_word("first-sync-confirm") : ""}
          onLibrarySync={devices.library.firstSync}
          onLibraryDecline={devices.library.declineFirstSync}
          onDone={(chosen) => {
            devices.clearJustPaired();
            if (chosen.length > 0) {
              devices.syncChosen(chosen);
            }
          }}
        />
      ) : (
        <div className="flex flex-col gap-1">
          {offered.add ? (
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" icon={MonitorSmartphone}
              ref={addButton}
              aria-disabled={addReason !== ""}
              aria-describedby={addReason ? reasonId : undefined}
              onClick={() => {
                if (addReason === "") {
                  devices.addDevice();
                }
              }}
            >
{sharing_word("add-device")}
</Button>
          </div>
          ) : null}
          {addReason && offered.add ? (
            <p id={reasonId} className={MUTED}>
              {addReason}
            </p>
          ) : null}
          {!paired && devices.browser && devices.restore ? (
            backup.plainRestore ? (
              <PlainRestoreForm backup={backup} />
            ) : devices.restore.form && devices.restore.form.where === "devices" ? (
              <RestoreFormView
                restore={devices.restore}
                backup={backup}
                server={server}
                joinFocus={() => document.querySelector<HTMLElement>("[data-join-open]")?.click()}
              />
            ) : (
              <>
                {restoreWhere === "devices" && !restoreOpenerHidden(restoreRunning, devices.restore.joinedStatus) ? (
                  <RestoreOpener restore={devices.restore} where="devices" reason={restoreOpenerReason(joinReason)} />
                ) : null}
                {/* The Account block's form shows the passkey's lines itself: one status, not two. */}
                {devices.restore.form ? null : <BackupLines backup={backup} />}
              </>
            )
          ) : null}
        </div>
      )}
    </section>
  );
}
