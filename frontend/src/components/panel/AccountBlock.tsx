// The Account block of the Share tab on a cloud's own origin (`specs/yccg-cloud/ux-notes.md`
// 14.1 to 14.9, criteria 22 to 27): the provider buttons, the outcome lines, the signed-in
// person with Sign out and the armed Sign out everywhere. Every sentence is `account_text`'s.

import { CircleUserRound, LogOut, RotateCcw, ShieldCheck } from "lucide-react";
import { type Ref, useEffect, useRef } from "react";

import { ARMED, MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { GLYPH, BUTTON_BASE, TEXT_LINK_CLASS, buttonClass } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { GraceLine } from "@/components/panel/CloudAccessLines";
import { DeleteAccountForm } from "@/components/panel/DeleteAccountForm";
import { WaitingRow } from "@/components/panel/DesktopSignIn";
import { LinkRow, LinkedWord } from "@/components/panel/LinkRow";
import { OldSpaceRow } from "@/components/panel/OldSpaceRow";
import { RestoreFormView, RestoreOpener } from "@/components/panel/RestoreForm";
import { StartHereForm } from "@/components/panel/StartHereForm";
import type { RecoveryApi } from "@/hooks/useRecoveryCode";
import type { StartHereApi } from "@/hooks/useStartHere";
import { startHereTexts } from "@/lib/startHereText";
import { restoreOpenerHidden } from "@/lib/restoreSteps";
import type { StartOverApi } from "@/hooks/useStartOver";
import { startOverTexts } from "@/lib/startOverText";
import type { KeyBackupApi } from "@/hooks/useKeyBackup";
import type { RestoreApi } from "@/hooks/useRestoreDevices";
import { SessionsSection } from "@/components/panel/SessionList";
import type { AccountApi, AccountView } from "@/hooks/useAccount";
import type { LinkApi } from "@/hooks/useLinkAccount";
import type { GraceView } from "@/lib/cloudAccess";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import { alertHome, buttonSelector, focusStep } from "@/lib/account";
import { accountTexts, alertText } from "@/lib/accountText";
import { ignoredKey } from "@/lib/sendArm";
import {
  account_provider_line,
  account_sign_in_app_tooltip,
  account_sign_in_tooltip,
  account_sign_in_with,
  account_signed_in_group,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The id of the armed Sign out everywhere in the arm hook. */
const ARM_ID = "account-sign-out-everywhere";

interface ViewProps {
  view: AccountView;
  headingRef?: Ref<HTMLHeadingElement>;
  rootRef?: Ref<HTMLElement>;
  onSignIn: (provider: string) => void;
  onSignOut: () => void;
  onSignOutEverywhere: () => void;
  /** Delete my account: the typed display name and the refocus of a cancelled check. */
  onDelete?: (name: string, refocus: () => void) => void;
  /** Link to my account: the row, the word "Linked" and the group's name (ux-notes 15.2). */
  link?: LinkApi;
  /** Restore my devices in a fresh signed-in browser (`specs/yccg-cloud` ux-notes 17.4): the row and
   * its form at the Link row's slot; absent where the entry is My devices' or there is none. */
  restore?: { api: RestoreApi; backup: KeyBackupApi; server: string; joinFocus: () => void; reason?: string };
  /** The cloud's grace for a signed-out browser (ux-notes 15.4): its end and Rust's sentence. */
  grace?: { view: GraceView; text: string } | null;
  /** Start over, the continuation and the Old cloud space row (`specs/yccg-cloud` b4b, ux-notes 17.7,
   * 17.8); absent where there is none (the desktop). */
  startOver?: StartOverApi;
  /** Start in this browser (`specs/yccg-cloud` c1b, ux-notes 19), and the recovery code it offers. */
  startHere?: StartHereApi;
  recovery?: RecoveryApi;
  /** My devices shows the deleted group: its alert says the account is gone, so the block adds
   * no "Your sign-in has ended." under it (b2b UX review M6). */
  groupDeleted?: boolean;
  /** Cancel while the desktop waits for the browser (Escape in the block does the same). */
  onCancel?: () => void;
  /** The Sessions disclosure (ux-notes 16.5): the Server row's address on the desktop, `""` in a
   * browser, and what to do when the cloud says this sign-in is over. */
  sessions?: { address: string; ended: () => void };
}

/** One provider's button with its outcome line under it. */
function ProviderRow({
  view,
  index,
  onSignIn,
  onCancel,
}: {
  view: AccountView;
  index: number;
  onSignIn: ViewProps["onSignIn"];
  onCancel?: () => void;
}) {
  const provider = view.providers[index];
  if (!provider) {
    return null;
  }
  const label = account_sign_in_with(provider.name);
  const pressed = view.busy === provider.id;
  const blocked = view.busy !== null && !pressed;
  const home = view.alert ? alertHome(view.alert, view.providers) : null;
  return (
    <div className="flex flex-col gap-1">
      <Button
        icon={CircleUserRound}
        data-account-first={index === 0 ? "" : undefined}
        data-account-provider={provider.id}
        className="w-full min-w-0 justify-start"
        busy={pressed}
        aria-disabled={blocked || undefined}
        tooltip={`${label}\n${view.app ? account_sign_in_app_tooltip(provider.name) : account_sign_in_tooltip(provider.name)}`}
        onClick={() => {
          if (view.busy === null) {
            onSignIn(provider.id);
          }
        }}
      >
        <span className="min-w-0 truncate">{label}</span>
      </Button>
      {pressed && view.waiting && onCancel ? (
        <WaitingRow provider={provider.name} address={view.waiting.address} onCancel={onCancel} />
      ) : null}
      {view.alert && home === provider.id ? <AlertLine>{alertText(view.alert, view.providers, view.cloud)}</AlertLine> : null}
    </div>
  );
}

/** Sign out everywhere: the first press arms it (red, its name and tooltip change), a press within
 * 400 ms is ignored, the second acts; 4 s, Escape, a press elsewhere or the focus leaving disarm. */
function SignOutEverywhere({ onAct, busy }: { onAct: () => void; busy: boolean }) {
  const arm = useDeleteArm();
  const text = accountTexts();
  const armed = arm.armed === ARM_ID;
  const label = armed ? text.signOutEverywhereArmed : text.signOutEverywhere;
  return (
    <span data-arm-zone={ARM_ID} className="flex">
      <Tooltip side="top" content={label}>
        <button
          type="button"
          data-arm-trash={ARM_ID}
          aria-label={label}
          aria-disabled={busy || undefined}
          className={armed ? `${BUTTON_BASE} px-3 ${ARMED}` : buttonClass("secondary")}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={() => {
            if (!busy) {
              arm.press(ARM_ID, text.signOutEverywhereArmed, () => {
                onAct();
                return "";
              });
            }
          }}
        >
          <LogOut {...GLYPH} aria-hidden />
          {text.signOutEverywhere}
        </button>
      </Tooltip>
      <span role="status" aria-live="polite" className="sr-only">
        {arm.status}
      </span>
    </span>
  );
}

/** State S and the retry after a failed start: Start with an empty cloud space, no confirm (ux-notes 17.7). */
function ContinueRow({ startOver }: { startOver: StartOverApi }) {
  const text = startOverTexts();
  return (
    <div className="flex flex-col gap-1">
      <Button
        icon={RotateCcw}
        data-start-empty=""
        className="w-full min-w-0 justify-start"
        busy={startOver.starting}
        aria-disabled={startOver.starting || startOver.tabReason !== "" || undefined}
        tooltip={startOver.tabReason || text.startEmptyTooltip}
        aria-description={startOver.tabReason || text.startEmptyTooltip}
        onClick={() => {
          if (!startOver.starting && startOver.tabReason === "") {
            startOver.continueEmpty();
          }
        }}
      >
        {startOver.starting ? text.starting : text.startEmpty}
      </Button>
      {startOver.notStarted !== "" && !startOver.starting ? <AlertLine>{startOver.notStarted}</AlertLine> : null}
    </div>
  );
}

/** The block as drawn from its view (the hook's, or a test's). */
export function AccountBlockView({
  view,
  headingRef,
  rootRef,
  onSignIn,
  onSignOut,
  onSignOutEverywhere,
  onDelete,
  onCancel,
  sessions,
  link,
  grace,
  groupDeleted,
  restore,
  startOver,
  startHere,
  recovery,
}: ViewProps) {
  const text = accountTexts();
  const me = view.me;
  const signedIn = me.signedIn;
  const rowAlert = view.alert && alertHome(view.alert, view.providers) === null ? view.alert : null;
  const linked = link?.linked === true || link?.oldGroup === true;
  // The slot under the provider line holds one control: while Start in this browser founds the
  // group or offers its code, no Link row and no Restore entry stand beside it.
  const founding = startHere?.show === "starting" || startHere?.show === "code";
  const group = me.signedIn ? account_signed_in_group(view.name, me.provider, me.admin, linked) : undefined;
  return (
    <section
      ref={rootRef}
      aria-label={text.account}
      aria-busy={link?.state.phase === "linking" || undefined}
      onKeyDown={(event) => {
        // Escape anywhere in the block acts as Cancel while the browser is waited for.
        if (event.key === "Escape" && view.waiting && onCancel) {
          event.preventDefault();
          event.stopPropagation();
          onCancel();
        }
      }}
      className="mt-2 flex flex-col gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pb-3"
    >
      <h3 ref={headingRef} tabIndex={-1} className="text-xs font-semibold text-[var(--toolbar-icon)] outline-none">
        {text.account}
      </h3>
      {!me.signedIn && view.ended && groupDeleted !== true ? (
        <p className={MUTED}>{text.sessionEnded}</p>
      ) : null}
      {!me.signedIn && view.still !== "" ? (
        <p className={MUTED}>{view.still}</p>
      ) : null}
      {!me.signedIn && view.deleted ? <p className={MUTED}>{text.accountDeleted}</p> : null}
      {!me.signedIn && grace ? <GraceLine grace={grace.view} text={grace.text} /> : null}
      {signedIn && me.signedIn ? (
        <div role="group" aria-label={group} className="flex flex-col gap-2">
          <div className="flex flex-col gap-0.5">
            <p className="truncate text-sm text-[var(--toolbar-icon)]" dir="auto" title={view.name}>
              {view.name}
            </p>
            <p className={MUTED}>
              {account_provider_line(me.provider, me.admin)}
              {linked ? <LinkedWord /> : null}
            </p>
          </div>
          {startOver?.continuation ? <ContinueRow startOver={startOver} /> : null}
          {startHere ? <StartHereForm startHere={startHere} recovery={recovery} /> : null}
          {link?.shown && !startOver?.continuation && !founding ? <LinkRow link={link} name={view.name} /> : null}
          {restore && !founding ? (
            restore.api.form && restore.api.form.where === "account" ? (
              <RestoreFormView
                restore={restore.api}
                backup={restore.backup}
                server={restore.server}
                joinFocus={restore.joinFocus}
                startOver={startOver}
              />
            ) : restoreOpenerHidden(restore.api.running, restore.api.joinedStatus) ? null : (
              <RestoreOpener restore={restore.api} where="account" reason={restore.reason} />
            )
          ) : null}
          {startHere?.already ? <AlertLine>{startHereTexts().alreadyStarted}</AlertLine> : null}
          {startOver && startOver.returnAlert !== "" ? <AlertLine>{startOver.returnAlert}</AlertLine> : null}
          {me.admin && !view.app ? (
            <a
              href="/#admin"
              target="_blank"
              rel="noopener"
              aria-label={text.openCloudAdminName}
              className={`${TEXT_LINK_CLASS} self-start text-xs`}
            >
              <ShieldCheck size={14} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />
              {text.openCloudAdmin}
            </a>
          ) : null}
          <div className="flex flex-wrap gap-2">
            <Button icon={LogOut} data-account-sign-out="" busy={view.signingOut} aria-disabled={view.signingOut || undefined} onClick={onSignOut}>
              {text.signOut}
            </Button>
            <SignOutEverywhere onAct={onSignOutEverywhere} busy={view.signingOut} />
          </div>
          {rowAlert ? <AlertLine>{alertText(rowAlert, view.providers, view.cloud)}</AlertLine> : null}
          {startOver?.oldRow ? <OldSpaceRow startOver={startOver} /> : null}
          {sessions ? <SessionsSection address={sessions.address} ended={sessions.ended} /> : null}
          {onDelete && !view.app ? <DeleteAccountForm view={view} onDelete={onDelete} /> : null}
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          {view.providers.map((provider, index) => (
            <ProviderRow key={provider.id} view={view} index={index} onSignIn={onSignIn} onCancel={onCancel} />
          ))}
          {view.alert && alertHome(view.alert, view.providers) === null && view.providers.length === 0 ? (
            <AlertLine>{alertText(view.alert, view.providers, view.cloud)}</AlertLine>
          ) : null}
        </div>
      )}
    </section>
  );
}

/** The one polite live region of the Account block. It stays mounted outside the Share tab (the
 * panel renders it), so a message set afterwards is announced once and a tab switch announces
 * nothing; the visible lines carry no live role of their own. */
export function AccountStatus({ text }: { text: string }) {
  return (
    <span role="status" aria-live="polite" className="sr-only">
      {text}
    </span>
  );
}

/** The block with its focus rules: after a return the heading, after a sign-out or a cancelled
 * check a provider button. Each wish is met once, when its element is on the page, and then used
 * up, so a tab that mounts later never takes the focus. Nothing while the cloud offers no login. */
export function AccountBlock({
  account,
  link,
  grace,
  groupDeleted,
  address = "",
  restore,
  startOver,
  startHere,
  recovery,
}: {
  startOver?: StartOverApi;
  startHere?: StartHereApi;
  recovery?: RecoveryApi;
  account: AccountApi;
  restore?: ViewProps["restore"];
  link?: LinkApi;
  grace?: ViewProps["grace"];
  groupDeleted?: boolean;
  /** The Server row's address: the desktop's sessions are asked of that cloud. */
  address?: string;
}) {
  const heading = useRef<HTMLHeadingElement>(null);
  const root = useRef<HTMLElement>(null);
  const { wish, settleWish } = account;
  const shown = account.view !== null;
  const providerCount = account.view?.providers.length ?? 0;
  const signedIn = account.view?.me.signedIn ?? false;
  useEffect(() => {
    if (!shown) {
      return;
    }
    const target = wish.button === null ? null : root.current?.querySelector<HTMLElement>(buttonSelector(wish.button));
    const step = focusStep(wish, { heading: heading.current !== null, button: target !== null && target !== undefined });
    if (step.act === "heading") {
      heading.current?.focus();
    } else if (step.act === "button") {
      target?.focus();
    }
    if (step.act !== null) {
      settleWish(step.wish);
    }
  }, [shown, wish, settleWish, providerCount, signedIn]);
  // A link that finished: the focus goes to Sign out (ux-notes 15.2), once. The group may show
  // linked (the account check) before `done` arrives or after it, so the edge is both together.
  const linkDone = link?.linked === true && link.state.settled === true;
  const wasDone = useRef(linkDone);
  useEffect(() => {
    // Only a link this page just made: a group found linked at load never has `settled`.
    if (linkDone && !wasDone.current) {
      root.current?.querySelector<HTMLElement>("[data-account-sign-out]")?.focus();
    }
    wasDone.current = linkDone;
  }, [linkDone]);
  // A sign-in that ended under an open Link confirm (the check of Link): the confirm and the
  // focus it held are gone, so the first provider button takes it (S7).
  const askingLink = link !== undefined && link.state.phase !== "idle";
  const was = useRef({ signedIn, askingLink });
  useEffect(() => {
    if (was.current.signedIn && !signedIn && was.current.askingLink) {
      settleWish({ ...wish, button: "" });
    }
    was.current = { signedIn, askingLink };
  }, [signedIn, askingLink, wish, settleWish]);
  if (account.view === null) {
    return null;
  }
  return (
    <AccountBlockView
      link={link}
      grace={grace}
      groupDeleted={groupDeleted}
      view={account.view}
      headingRef={heading}
      rootRef={root}
      onSignIn={account.signIn}
      onSignOut={account.signOut}
      onSignOutEverywhere={account.signOutEverywhere}
      onDelete={account.deleteAccount}
      onCancel={account.cancel}
      sessions={{ address, ended: account.check }}
      restore={restore}
      startOver={startOver}
      startHere={startHere}
      recovery={recovery}
    />
  );
}
