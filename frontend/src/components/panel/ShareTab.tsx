import { FolderPlus, Plus, X } from "lucide-react";
import { useEffect } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { AccountBlock } from "@/components/panel/AccountBlock";
import { EndedBlock } from "@/components/panel/EndedBlock";
import { CloudAddressRow } from "@/components/panel/CloudOriginParts";
import { CloudFinder } from "@/components/panel/CloudFinder";
import { AdminChangeLine, MembershipNotices } from "@/components/panel/MembershipNotices";
import { MyDevicesBlock } from "@/components/panel/MyDevicesBlock";
import { PlainAddressNotice } from "@/components/panel/PlainAddressNotice";
import { ParticipantList } from "@/components/panel/ParticipantList";
import { InviteBlock, JoinEntry } from "@/components/panel/ShareInviteJoin";
import { SettingField } from "@/components/panel/ShareSettingField";
import { InvitePersonButton, TryAgain, WorkspaceShareBlock, inviteBlocker } from "@/components/panel/WorkspaceShareBlock";
import type { AccountApi } from "@/hooks/useAccount";
import type { LinkApi } from "@/hooks/useLinkAccount";
import { accountTexts } from "@/lib/accountText";
import { linkButtonShown } from "@/lib/linkAccount";
import type { StartHereApi } from "@/hooks/useStartHere";
import type { StartOverApi } from "@/hooks/useStartOver";
import { accountHasSpace } from "@/lib/startOver";
import { startOverTexts } from "@/lib/startOverText";
import { addressTexts } from "@/hooks/useAddressChange";
import type { CollaborationApi } from "@/hooks/useCollaboration";
import type { DevicesApi } from "@/hooks/useDevices";
import type { MakeWorkspaceApi } from "@/hooks/useMakeWorkspace";
import { useKeyBackup } from "@/hooks/useKeyBackup";
import { restoreEntry } from "@/lib/recoveryCode";
import { groupDrawn } from "@/lib/restoreSteps";
import type { MembershipApi } from "@/hooks/useMembership";
import { useServerDelete } from "@/hooks/useServerDelete";
import type { WorkspaceSyncApi } from "@/hooks/useWorkspaceSync";
import { myDeviceIds } from "@/lib/devicesApi";
import { ENTER_A_NAME, foreignParticipants, recoveryMemberIds, sessionNeeded } from "@/lib/recoveryCode";
import type { GraceView } from "@/lib/cloudAccess";
import { cloudLineOf } from "@/lib/cloudLine";
import { frozenWarning } from "@/lib/frozenWarning";
import { normalizedAddress, viewShown } from "@/lib/relaySocket";
import {
  account_grace_line,
  membership_you_left_line,
  sharing_make_workspace_confirm,
  sharing_word,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";

/** The open workspace as the Share tab's Workspace block needs it (`specs/0095-workspace`). */
export interface ShareTabWorkspace {
  /** A workspace is open. */
  open: boolean;
  name: string;
  /** Its document count from the scan. */
  documents: number;
  sync: WorkspaceSyncApi;
}

/** The grace of a signed-out browser: its end and the Account block's sentence (the desktop's own
 * line is in My devices). `null` while no grace runs or this is the desktop. */
function browserGrace(devices: DevicesApi | undefined): { view: GraceView; text: string } | null {
  const grace = devices?.view?.grace ?? null;
  return grace && grace.line === "" ? { view: grace, text: account_grace_line(grace.end) } : null;
}

interface ShareTabProps {
  /** The Account block (`specs/yccg-cloud` b1): nothing off a cloud whose login is off. */
  account?: AccountApi;
  /** Link to my account in that block (`specs/yccg-cloud` b2). */
  link?: LinkApi;
  /** Start over, the continuation and the Old cloud space row (`specs/yccg-cloud` b4b). */
  startOver?: StartOverApi;
  /** Start in this browser (`specs/yccg-cloud` c1b). */
  startHere?: StartHereApi;
  collab: CollaborationApi;
  onReturnFocus: () => void;
  /** The open workspace's sharing; absent while none is open and in the browser without one. */
  workspace?: ShareTabWorkspace;
  /** The desktop: a person's link joins and Invite person is offered (`specs/0105` criterion
   * 19: the browser takes part only as one of my devices). */
  desktop: boolean;
  /** Make a workspace for this file (`specs/0105` criteria 7 to 9). */
  makeWorkspace: MakeWorkspaceApi;
  /** The panel's body is shown: the reachability check runs only then (ADR 0044 decision 9). */
  visible: boolean;
  /** My devices (`specs/0096-own-devices-sync`); absent in the browser until its slice. */
  devices?: DevicesApi;
  /** Roles, leave, add back and the notices (`specs/0097-membership-lifecycle`). */
  membership: MembershipApi;
}

/** How often the reachability line re-checks the server while the tab is shown (ms). */
const REACH_POLL_MS = 5000;

/** Sharing works on workspaces (`specs/0105` criteria 7 to 9): one line, and for a saved file on
 * the desktop the button with its inline confirm naming the new folder. */
function MakeWorkspaceBlock({ make }: { make: MakeWorkspaceApi }) {
  return (
    <div className="flex flex-col gap-2">
      <p className={MUTED}>{sharing_word("works-on-workspaces")}</p>
      {make.offered && make.folder === null ? (
        <Button icon={FolderPlus}  onClick={make.ask}>
{sharing_word("make-workspace")}
</Button>
      ) : null}
      {make.offered && make.folder !== null ? (
        <div role="group" aria-label={sharing_word("make-workspace")} className="flex flex-col gap-2">
          <p className="break-all text-sm text-[var(--toolbar-icon)]">
            {sharing_make_workspace_confirm(make.folder, make.fileName)}
          </p>
          <div className="flex flex-wrap gap-2">
            <Button variant="primary" icon={Plus} autoFocus onClick={make.confirm}>
              Make workspace
            </Button>
            <Button icon={X} onClick={make.cancel}>
              Cancel
            </Button>
          </div>
        </div>
      ) : null}
      {make.failure ? (
        <AlertLine>
          {make.failure}
        </AlertLine>
      ) : null}
    </div>
  );
}

/**
 * The Share tab (`specs/0105-sharing-concept`): the server and name settings, the open
 * workspace with its Sync switch, Invite person and people, Make a workspace for a file outside
 * one, My devices, and the one Join entry. Nothing here shares a single document.
 */
export function ShareTab({ account, link, startOver, startHere, collab, onReturnFocus, workspace, desktop, makeWorkspace, visible, devices, membership }: ShareTabProps) {
  const { view } = collab;
  // The passkey backup is the page's one (its Use a passkey sits in the Restore form too), and
  // Restore my devices has one entry: the Account block's row or My devices (ux-notes 17.1).
  const backup = useKeyBackup(devices);
  const restoreWhere = restoreEntry({
    desktop,
    inGroup: groupDrawn(devices?.view, devices?.joining === true),
    signedIn: account?.view?.me.signedIn === true,
    accountLinked: accountHasSpace(account?.view?.linkedGroup, account?.view?.old),
  });
  // A founding runs: nothing of the new group shows or takes the focus before its link is confirmed.
  const held = startOver?.held === true || startHere?.held === true;
  const workspaceView = view.workspace ?? null;
  // A render body: the module may not be loaded yet.
  const server = normalizedAddress(collab.server);
  const serverText = server === "" ? collab.server : viewShown(server);
  const { checkServer } = collab;
  const ended = membership.ended;
  // While the tab is shown with a server set and no link, the reachability line re-checks every
  // 5 s; a link shows its own state. The check stops with the tab (ADR 0044 decision 9).
  const linked = view.live && (view.shared || workspaceView != null);
  useEffect(() => {
    if (!visible || server === "" || linked) {
      return undefined;
    }
    checkServer();
    const timer = window.setInterval(checkServer, REACH_POLL_MS);
    return () => window.clearInterval(timer);
  }, [visible, server, linked, checkServer]);

  // The tab shown re-reads who is signed in (ux-notes 14.3); the window focus does the same.
  const checkAccount = account?.check;
  const watchAccount = account?.watch;
  useEffect(() => {
    watchAccount?.(visible);
    if (visible) {
      checkAccount?.();
    }
    return () => watchAccount?.(false);
  }, [visible, checkAccount, watchAccount]);

  const serverDelete = useServerDelete(collab, workspace?.open ? workspace.name : "", devices?.stopSyncing);
  const serverReason =
    server === ""
      ? "Set a server address."
      : collab.serverRefusal !== ""
        ? addressTexts().useWss
        : collab.reach === "unreachable"
        ? "Cannot reach the server."
        : collab.name === ""
          ? ENTER_A_NAME
          : "";
  // My own devices among the participants of a synced workspace (0096 ux-notes 6.1).
  const myDevices = myDeviceIds(devices);
  const others = foreignParticipants(view.participants, myDevices, devices?.ownCodes ?? []).map((p) => p.label);
  const participantList =
    view.participants.length > 0 ? <ParticipantList view={view} myDevices={myDevices} codes={recoveryMemberIds(devices?.view)} membership={membership} /> : null;
  // A stored plain address is a standing state of the workspace block, above the people.
  const plainNotice =
    devices && devices.address.workspacePlain !== "" ? (
      <PlainAddressNotice scope="workspace" address={devices.address} shown={devices.address.workspacePlain} />
    ) : null;
  const notices = (
    <>
      {plainNotice}
      <MembershipNotices view={view} membership={membership} />
    </>
  );
  // A workspace the maker left from every device: the switch says so (ux-notes 5.4).
  const workspaceId = workspaceView?.id ?? "";
  const leftLine =
    workspace?.open && devices && (devices.leftIds.includes(workspaceId) || ended?.left === true)
      ? membership_you_left_line(workspace.name)
      : "";
  const reachLine =
    collab.reach === "reaching"
      ? "Reaching..."
      : collab.reach === "reachable"
        ? "Connected"
        : collab.reach === "unreachable"
          ? `Cannot reach ${viewShown(server)}.`
          : "";
  const paired = devices?.view != null && !devices.view.removed;
  // On a cloud's origin (ux-notes 5.1 to 5.3): a read-only Server row; where nothing of the cloud
  // works here, no Server row and no Join, and one line in My devices.
  const cloudLine = cloudLineOf(collab.cloud);
  const onCloud = collab.cloud.kind === "cloud";
  const serverField = (
    <SettingField
      key={serverText}
      label="Server"
      // The shown form of ux-notes 2.1: what is shown, typed back, gives the same address;
      // the full stored form is the tooltip.
      value={serverText}
      title={server}
      placeholder="Server address"
      onCommit={collab.setServer}
      standing={collab.serverRefusal}
      // The reachability line is absent while the field shows a refusal (ux-notes 3.1).
      below={
        reachLine ? (
          <div className="flex items-center gap-2">
            <p role="status" aria-live="polite" className={`${MUTED} min-w-0 flex-1`}>
              {reachLine}
            </p>
            {collab.reach === "unreachable" ? (
              <TryAgain
                onPress={() => {
                  // Checks the server again and retries every waiting link at once.
                  collab.checkServer();
                  collab.reconnect();
                  devices?.retryNow();
                }}
              />
            ) : null}
          </div>
        ) : null
      }
    />
  );
  const inviteContext = {
    desktop,
    serverSet: server !== "",
    serverReachable: collab.reach !== "unreachable",
    nameSet: collab.name !== "",
    serverPlain: collab.serverRefusal !== "",
    workspacePlain: (devices?.address.workspacePlain ?? "") !== "",
    groupPlain: (devices?.address.groupPlain ?? "") !== "",
  };
  return (
    <div className="flex flex-col gap-3">
      <AdminChangeLine membership={membership} />
      <div className="flex flex-col gap-2">
        {cloudLine ? null : linked ? (
          <div className="flex flex-col gap-1">
            <span className="text-xs text-[var(--toolbar-icon)]">Server</span>
            <p className="truncate text-sm text-[var(--toolbar-icon)]">{view.serverShown}</p>
          </div>
        ) : onCloud ? (
          <CloudAddressRow address={server} />
        ) : (
          desktop ? (
            <CloudFinder field={serverField} setServer={collab.setServer} visible={visible} />
          ) : (
            serverField
          )
        )}
        {account ? <AccountBlock account={account} link={link} startOver={startOver} startHere={startHere} recovery={devices?.recovery} address={desktop ? server : ""} grace={browserGrace(devices)}
            groupDeleted={devices?.view?.deleted === true}
            restore={
              restoreWhere === "account" && devices?.restore
                ? {
                    api: devices.restore,
                    backup,
                    server: collab.server,
                    reason: devices.tabReason,
                    joinFocus: () => document.querySelector<HTMLElement>("[data-join-open]")?.click(),
                  }
                : undefined
            }
          /> : null}
        <SettingField
          key={collab.name}
          label="Name shown to others"
          value={collab.name}
          onCommit={collab.setName}
        />
        {collab.passphrase ? (
          <SettingField
            label={
              collab.passphrase.exists
                ? "This device has no credential store. Passphrase of the key file"
                : "This device has no credential store. Set a passphrase for the key file"
            }
            value=""
            onCommit={(text) => {
              collab.submitPassphrase(text);
              return "";
            }}
          />
        ) : null}
        {collab.passphrase?.wrong ? (
          <AlertLine>
            This passphrase does not open the key file.
          </AlertLine>
        ) : null}
      </div>

      {workspace?.open ? (
        <WorkspaceShareBlock
          name={workspace.name}
          view={view}
          collab={collab}
          invite={inviteContext}
          others={others}
          sync={workspace.sync}
          participants={participantList}
          notices={notices}
          ended={ended ? <EndedBlock membership={membership} /> : null}
          serverDelete={serverDelete}
          onReturnFocus={onReturnFocus}
          devices={
            devices && paired
              ? {
                  on: devices.openSynced,
                  switching: devices.switching,
                  failure: devices.switchFailure,
                  otherNames: devices.otherNames,
                  // An ended workspace is never shared anew by the switch (`specs/0097` 5.4).
                  switchOn: ended ? membership.clearLeftMark : devices.switchOn,
                  switchOff: devices.switchOff,
                  cancel: devices.cancelSwitch,
                  reconnect: () => {
                    collab.reconnect();
                    devices.retryNow();
                  },
                  leftLine,
                }
              : undefined
          }
        />
      ) : workspaceView && !workspaceView.joining ? (
        /* The session carries a shared workspace's link while no workspace is open in the tree
           (a document of it opened on its own, a join still settling): its people and Invite
           person stay reachable (customer 2026-11-09). */
        <section aria-label={`Workspace ${workspaceView.name}`} className="flex flex-col gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pb-3">
          <div className="flex items-baseline justify-between gap-2">
            <p className="min-w-0 truncate text-sm font-semibold text-[var(--toolbar-icon)]" title={workspaceView.name}>
              {workspaceView.name}
            </p>
            <span className={MUTED}>{view.live ? workspaceView.people : ""}</span>
          </div>
          {view.live ? (
            <>
              <p role="status" aria-live="polite" className={MUTED}>
                {workspaceView.receiving ?? view.stateLine}
              </p>
              {notices}
              {inviteBlocker(inviteContext, true, true, view.admin === true, false) === "" ? (
                <InviteBlock collab={collab} />
              ) : (
                <InvitePersonButton blocker={inviteBlocker(inviteContext, true, true, view.admin === true, false)} onPress={() => undefined} />
              )}
              {participantList}
            </>
          ) : null}
        </section>
      ) : workspaceView ? null : (
        <>
          <MakeWorkspaceBlock make={makeWorkspace} />
          {/* Invite person needs a workspace: greyed with the reason (customer feedback on
              PR #298). */}
          <InvitePersonButton blocker={inviteBlocker(inviteContext, false, false, false, false)} onPress={() => undefined} />
        </>
      )}

      {devices ? (
        // Hidden, not unmounted, while the new group is being started (Start with an empty cloud
        // space, Start in this browser): nothing of it shows or takes the focus before the link is confirmed.
        <div className={held ? "hidden" : "contents"} data-held={held || undefined}>
        <MyDevicesBlock
          devices={devices}
          server={server}
          reason={serverReason}
          onReturnFocus={onReturnFocus}
          frozenWarning={devices.openSynced ? frozenWarning(membership.frozen) : ""}
          cloudLine={cloudLine}
          backup={backup}
          restoreWhere={restoreWhere}
          startFirst={startHere?.first ?? ""}
          otherSite={!desktop && collab.cloud.kind !== "cloud"}
          leaveDescription={linkButtonShown(link?.state.alert ?? null) ? "" : accountTexts().leaveAfterFoundingLost}
          sessionNeeded={sessionNeeded({
            login: account?.view?.login,
            signedIn: account?.view?.me.signedIn === true,
            graceRunning: devices.view?.grace != null,
          })}
        />
        </div>
      ) : null}

      {cloudLine ? null : (
        <JoinEntry collab={collab} workspace={desktop ? workspace?.sync : undefined} devices={devices} server={server} held={held ? startOverTexts().starting : ""} />
      )}
    </div>
  );
}
