import { Plus, RefreshCw, UserPlus, X } from "lucide-react";
import { AccessAlert } from "@/components/panel/CloudAccessLines";
import { DeletedAlert, ServerDeleteControl, ServerStorageLines } from "@/components/panel/ServerDelete";
import type { ServerDeleteApi } from "@/hooks/useServerDelete";
import { askedHere } from "@/lib/serverDelete";
import { GLYPH } from "@/components/ui/looks";
import { type ReactNode, useEffect, useId, useRef, useState } from "react";

import { ArmLines, BUTTON, MUTED, OUTLINE } from "@/components/panel/devicesUi";
import { InviteBlock } from "@/components/panel/ShareInviteJoin";
import { Tooltip } from "@/components/ui/tooltip";
import { addressTexts } from "@/hooks/useAddressChange";
import { useArm } from "@/hooks/useArm";
import type { CollaborationApi, ShareView } from "@/hooks/useCollaboration";
import type { WorkspaceSyncApi } from "@/hooks/useWorkspaceSync";
import {
  devices_switch_on_line,
  devices_text,
  membership_word,
  sharing_invite_blocker,
  sharing_word,
  sharing_workspace_state,
  sync_text_for_host,
  workspace_not_added_text,
  workspace_uploading_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { isTauri } from "@/platform/host";
import { Button } from "@/components/ui/button";
import { ToggleButton } from "@/components/ui/toggle-button";
import { AlertLine } from "@/components/ui/notice";

/** The switch "Sync to my devices" (`specs/0096-own-devices-sync` ux-notes 6): present while this
 * device is in a device group. */
export interface DevicesSwitch {
  /** Whether the devices list marks the open workspace on. */
  on: boolean;
  /** "on", "off" or "leave" while a switch runs. */
  switching: "" | "on" | "off" | "leave";
  /** Why the last switch failed, or empty (the alert with Try again). */
  failure: string;
  /** The other devices' names. */
  otherNames: string[];
  switchOn: () => void;
  /** "" when started, else why not (shown under the armed switch). */
  switchOff: () => string;
  /** Turns a running switch back (the switch is always operable, customer feedback PR #281). */
  cancel: () => void;
  /** Reconnects every waiting link at once (Try again). */
  reconnect: () => void;
  /** "You left Box job." when the maker left it from every device (`specs/0097` 5.4). */
  leftLine?: string;
}

/** The 28 px "Try again" icon button (`RefreshCw`), on the switch row and the Server field. */
export function TryAgain({ onPress }: { onPress: () => void }) {
  const label = devices_text("try-again");
  return (
    <Tooltip side="left" content={label}>
      <button type="button" aria-label={label} className={`${BUTTON} ${OUTLINE} w-7 border-transparent pointer-coarse:w-9`} onClick={onPress}>
        <RefreshCw {...GLYPH} aria-hidden />
      </button>
    </Tooltip>
  );
}

/** The facts of the Share tab that decide whether Invite person can work, apart from the
 * workspace's own state (customer feedback on PR #298; the rule is `curvyo-ui-core`'s). */
export interface InviteContext {
  desktop: boolean;
  serverSet: boolean;
  serverReachable: boolean;
  nameSet: boolean;
  /** The tab's Server setting is a stored plain address (never dialled). */
  serverPlain: boolean;
  /** The open workspace's own address is a stored plain one. */
  workspacePlain: boolean;
  /** My devices' address is a stored plain one. */
  groupPlain: boolean;
}

/** Whether what Invite person or the Sync switch would start has to use a stored plain address:
 * a linked workspace uses its own, a local one starts on the tab's server or the group's. */
export function addressIsPlain(context: InviteContext, linked: boolean): boolean {
  return linked ? context.workspacePlain : context.serverPlain || context.groupPlain;
}

/** Why Invite person is greyed, or "" when it works. */
export function inviteBlocker(context: InviteContext, workspaceOpen: boolean, linked: boolean, admin: boolean, busy: boolean): string {
  // A stored plain address is the reason that comes first: R1 ("Use the server's wss:// address.").
  if (workspaceOpen && addressIsPlain(context, linked)) {
    return addressTexts().useWss;
  }
  return sharing_invite_blocker(
    context.desktop,
    workspaceOpen,
    context.serverSet,
    context.serverReachable || linked,
    context.nameSet,
    linked,
    admin,
    busy,
  );
}

/** Invite person, greyed with its reason as tooltip and description when it cannot work. */
export function InvitePersonButton({ blocker, onPress }: { blocker: string; onPress: () => void }) {
  const button = (
    <Button icon={UserPlus}
      data-invite-person
      aria-disabled={blocker !== ""}
      aria-description={blocker || undefined}
      
      onClick={() => {
        if (blocker === "") {
          onPress();
        }
      }}
    >
{sharing_word("invite-person")}
</Button>
  );
  return blocker ? (
    <Tooltip side="left" content={blocker}>
      {button}
    </Tooltip>
  ) : (
    button
  );
}

interface WorkspaceShareBlockProps {
  /** The open workspace's name (its folder's). */
  name: string;
  view: ShareView;
  collab: CollaborationApi;
  /** What else decides whether Invite person can work. */
  invite: InviteContext;
  /** The people other than my devices in the workspace. */
  others: string[];
  sync: WorkspaceSyncApi;
  /** My devices' switch; absent while this device is in no device group. */
  devices?: DevicesSwitch;
  /** The participant list of the shared workspace. */
  participants: ReactNode;
  /** The Notices block (`specs/0097` ux-notes 4), above the people. */
  notices?: ReactNode;
  /** The Removed block of a workspace this device was removed from or left (ux-notes 7). */
  ended?: ReactNode;
  /** "Delete from server" and the deleted alert (`specs/yccg-cloud` ux-notes 7.4, 7.5). */
  serverDelete: ServerDeleteApi;
  onReturnFocus: () => void;
}

/**
 * The Share tab's Workspace block (`specs/0105` criteria 10 to 15, the Sync switch removed by
 * the customer on PR #298): headed by the workspace's name and its state (Local, Synced, Shared);
 * Invite person, which in a Local workspace starts sharing it in one confirm; "Sync to my
 * devices" while this device is in a device group; the people once it syncs.
 */
export function WorkspaceShareBlock({
  name,
  view,
  collab,
  invite,
  others,
  sync,
  devices,
  participants,
  notices,
  ended,
  serverDelete,
  onReturnFocus,
}: WorkspaceShareBlockProps) {
  const arm = useArm("sync-switch");
  const [confirm, setConfirm] = useState(false);
  const [inviteAfterSync, setInviteAfterSync] = useState(false);
  const linked = view.workspace != null && view.live && !view.workspace.joining;
  // The switch is off-limited on a stored plain address: greyed with R1 under it (ux-notes 3.2),
  // unless it is on (turning it off writes nothing to the address).
  const switchReasonId = useId();
  const switchPlain = addressIsPlain(invite, linked) && !devices?.on;
  const sharing = sync.share.kind === "uploading" || sync.share.kind === "waiting" || devices?.switching === "on";
  const synced = linked || devices?.on === true;
  const othersIn = linked && others.length > 0;
  const switching = sharing || (devices !== undefined && devices.switching !== "");
  const deletedAlert = view.deleted != null && !askedHere(view.deleted, serverDelete.state.phase) ? sync_text_for_host(view.deleted.alert, isTauri) : "";
  // Before OK the Share tab says what the File tab says: "Deleted on the server".
  // The state word of a cloud that refused this device ("Login required") takes the place too.
  const state = deletedAlert ? view.stateLine : view.access ? view.access.word : sharing ? devices_text("sharing-header") : sharing_workspace_state(synced, othersIn);
  // Invite person in a Local workspace: the invite is written once the workspace syncs, once.
  const inviteNow = inviteAfterSync && linked && view.admin === true;
  const invited = useRef(false);
  const connected = view.state === "connected";
  useEffect(() => {
    if (inviteNow && connected && !invited.current) {
      invited.current = collab.createInvite() === "";
    }
  }, [inviteNow, connected, collab]);
  // A Share that failed ends the pending invite.
  const failed = sync.share.kind === "failed";
  const [seenFailed, setSeenFailed] = useState(failed);
  if (failed !== seenFailed) {
    setSeenFailed(failed);
    if (failed) {
      setInviteAfterSync(false);
    }
  }

  // Invite person starts sharing as needed; in a device group it also syncs to my devices.
  const startSharing = () => (devices ? devices.switchOn() : sync.shareWorkspace());
  const failure = devices?.failure || (sync.share.kind === "failed" ? sync.share.text : "");
  const blocker = inviteBlocker(invite, true, linked, view.admin === true, sharing);
  const storage = view.workspace?.storage;
  const deleteView = view.workspace?.delete;
  const deleting = serverDelete.state.phase === "deleting";
  const section = useRef<HTMLElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  // A deleted workspace went local here: the focus goes to Invite person (ux-notes 7.4).
  const wentLocal = serverDelete.wentLocal;
  const seenLocal = useRef(wentLocal);
  const [focusInvite, setFocusInvite] = useState(false);
  useEffect(() => {
    if (wentLocal !== seenLocal.current) {
      seenLocal.current = wentLocal;
      // An invite that was open at the deletion ends with it, or Invite person stays hidden.
      setInviteAfterSync(false);
      invited.current = false;
      setConfirm(false);
      setFocusInvite(true);
    }
  }, [wentLocal]);
  useEffect(() => {
    // After the render that shows the button again.
    // The flag stays until the button exists: on a device that did not ask, the deleted alert
    // still hides it in the render where the flag is set.
    if (!focusInvite) {
      return;
    }
    const button = section.current?.querySelector<HTMLButtonElement>("[data-invite-person]");
    if (button) {
      setFocusInvite(false);
      button.focus();
    }
  }, [focusInvite, deletedAlert]);
  const line =
    sync.share.kind === "uploading"
      ? workspace_uploading_text(sync.share.done, sync.share.total)
      : devices?.switching === "off"
        ? devices_text("stopping")
        : devices?.switching === "leave"
          ? membership_word("leaving")
          : devices?.on && !sharing
            ? devices_switch_on_line(devices.otherNames.length)
            : (devices?.leftLine ?? "");

  return (
    <section
      ref={section}
      aria-label={`Workspace ${name}`}
      aria-description={storage?.description || undefined}
      aria-busy={deleting || undefined}
      className="flex flex-col gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pb-3"
    >
      <div className="flex items-baseline justify-between gap-2">
        <p className="min-w-0 truncate text-sm font-semibold text-[var(--toolbar-icon)]" title={name}>
          {name}
        </p>
        {storage?.description ? (
          <Tooltip side="left" content={storage.description}>
            <span className={MUTED}>{state}</span>
          </Tooltip>
        ) : (
          <span className={MUTED}>{state}</span>
        )}
      </div>
      {deletedAlert ? <DeletedAlert alert={deletedAlert} onOk={serverDelete.ok} /> : null}
      <AccessAlert access={view.access} scope="workspace" />
      {!synced && ended ? ended : null}
      {devices ? (
        <div {...arm.zone} className="flex flex-col gap-1" aria-busy={switching}>
          <ToggleButton icon={RefreshCw}
            label={sharing_word("sync-to-my-devices")}
            pressed={(devices.on && devices.switching !== "leave") || sharing}
            armed={arm.armed}
            extra={{ ...arm.control, ...(switchPlain ? { "aria-disabled": "true", "aria-describedby": switchReasonId } : {}) }}
            onReturnFocus={() => {
              if (!devices.on) {
                onReturnFocus();
              }
            }}
            onPressedChange={(next) => {
              if (devices.switching === "leave") {
                return;
              }
              if (switching) {
                // A running switch turns back at once: nothing was written yet.
                devices.cancel();
                setInviteAfterSync(false);
                return;
              }
              if (!next) {
                arm.press(devices.switchOff);
                return;
              }
              // On acts at once (`0096`, customer 2026-11-09); greyed for the same reasons as
              // Invite person, apart from the role.
              if (inviteBlocker(invite, true, linked, true, sharing) === "") {
                devices.switchOn();
              }
            }}
          />
          <ArmLines arm={arm} />
          {switchPlain ? (
            <p id={switchReasonId} className={MUTED}>
              {addressTexts().useWss}
            </p>
          ) : null}
        </div>
      ) : null}
      {line ? (
        <p role="status" aria-live="polite" className={MUTED}>
          {line}
        </p>
      ) : null}
      {confirm ? (
        <div role="group" aria-label={sharing_word("sync-confirm")} className="flex flex-col gap-2">
          <p className="text-sm text-[var(--toolbar-icon)]">{sharing_word("sync-confirm")}</p>
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" icon={Plus}
              autoFocus
              onClick={() => {
                invited.current = false;
                setInviteAfterSync(true);
                setConfirm(false);
                startSharing();
              }}
            >
              {sharing_word("invite-person")}
            </Button>
            <Button icon={X} onClick={() => setConfirm(false)}>
              Cancel
            </Button>
          </div>
        </div>
      ) : null}
      {failure && !switching && !synced ? (
        <div className="flex items-start gap-2">
          <AlertLine className="min-w-0 flex-1">
            {failure}
          </AlertLine>
          <TryAgain
            onPress={() => {
              devices?.reconnect();
              startSharing();
            }}
          />
        </div>
      ) : null}
      {linked ? (
        <p role="status" aria-live="polite" className={MUTED}>
          {view.workspace?.receiving ?? view.stateLine}
        </p>
      ) : null}
      {linked ? <ServerStorageLines storage={storage} /> : null}
      {linked ? notices : null}
      {linked && blocker === "" ? (
        <InviteBlock
          collab={collab}
          shown={inviteNow && collab.invite !== null}
          onClose={() => {
            setInviteAfterSync(false);
            invited.current = false;
          }}
        />
      ) : confirm || (inviteAfterSync && !linked) || deletedAlert ? null : (
        <InvitePersonButton blocker={blocker} onPress={() => setConfirm(true)} />
      )}
      {linked ? participants : null}
      {linked && deleteView ? (
        <ServerDeleteControl
          api={serverDelete}
          delete={deleteView}
          buttonRef={deleteButton}
          tryAgain={<TryAgain onPress={serverDelete.request} />}
        />
      ) : null}
      {sync.notAdded.length > 0 ? (
        <p role="status" className={MUTED}>
          {workspace_not_added_text(JSON.stringify(sync.notAdded))}
        </p>
      ) : null}
    </section>
  );
}
