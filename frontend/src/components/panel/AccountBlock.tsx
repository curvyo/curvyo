// The Account block of the Share tab on a cloud's own origin (`specs/yccg-cloud/ux-notes.md`
// 14.1 to 14.9, criteria 22 to 27): the provider buttons, the outcome lines, the signed-in
// person with Sign out and the armed Sign out everywhere. Every sentence is `account_text`'s.

import { CircleUserRound, LogOut } from "lucide-react";
import { type Ref, useEffect, useRef } from "react";

import { ARMED, MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { GLYPH, BUTTON_BASE, buttonClass } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import type { AccountApi, AccountView } from "@/hooks/useAccount";
import { useDeleteArm } from "@/hooks/useDeleteArm";
import { alertHome, buttonSelector, focusStep } from "@/lib/account";
import { accountTexts, alertText } from "@/lib/accountText";
import { ignoredKey } from "@/lib/sendArm";
import {
  account_provider_line,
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
}

/** One provider's button with its outcome line under it. */
function ProviderRow({ view, index, onSignIn }: { view: AccountView; index: number; onSignIn: ViewProps["onSignIn"] }) {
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
        tooltip={`${label}\n${account_sign_in_tooltip(provider.name)}`}
        onClick={() => {
          if (view.busy === null) {
            onSignIn(provider.id);
          }
        }}
      >
        <span className="min-w-0 truncate">{label}</span>
      </Button>
      {view.alert && home === provider.id ? <AlertLine>{alertText(view.alert, view.providers)}</AlertLine> : null}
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

/** The block as drawn from its view (the hook's, or a test's). */
export function AccountBlockView({ view, headingRef, rootRef, onSignIn, onSignOut, onSignOutEverywhere }: ViewProps) {
  const text = accountTexts();
  const me = view.me;
  const signedIn = me.signedIn;
  const rowAlert = view.alert && alertHome(view.alert, view.providers) === null ? view.alert : null;
  const group = me.signedIn ? account_signed_in_group(view.name, me.provider, me.admin) : undefined;
  return (
    <section
      ref={rootRef}
      aria-label={text.account}
      className="mt-2 flex flex-col gap-2 border-b border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] pb-3"
    >
      <h3 ref={headingRef} tabIndex={-1} className="text-xs font-semibold text-[var(--toolbar-icon)] outline-none">
        {text.account}
      </h3>
      {!me.signedIn && view.ended ? (
        <p className={MUTED}>{text.sessionEnded}</p>
      ) : null}
      {!me.signedIn && view.still !== "" ? (
        <p className={MUTED}>{view.still}</p>
      ) : null}
      {signedIn && me.signedIn ? (
        <div role="group" aria-label={group} className="flex flex-col gap-2">
          <div className="flex flex-col gap-0.5">
            <p className="truncate text-sm text-[var(--toolbar-icon)]" dir="auto" title={view.name}>
              {view.name}
            </p>
            <p className={MUTED}>{account_provider_line(me.provider, me.admin)}</p>
          </div>
          <div className="flex flex-wrap gap-2">
            <Button icon={LogOut} busy={view.signingOut} aria-disabled={view.signingOut || undefined} onClick={onSignOut}>
              {text.signOut}
            </Button>
            <SignOutEverywhere onAct={onSignOutEverywhere} busy={view.signingOut} />
          </div>
          {rowAlert ? <AlertLine>{alertText(rowAlert, view.providers)}</AlertLine> : null}
        </div>
      ) : (
        <div className="flex flex-col gap-2">
          {view.providers.map((provider, index) => (
            <ProviderRow key={provider.id} view={view} index={index} onSignIn={onSignIn} />
          ))}
          {view.alert && alertHome(view.alert, view.providers) === null && view.providers.length === 0 ? (
            <AlertLine>{alertText(view.alert, view.providers)}</AlertLine>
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
export function AccountBlock({ account }: { account: AccountApi }) {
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
  if (account.view === null) {
    return null;
  }
  return (
    <AccountBlockView
      view={account.view}
      headingRef={heading}
      rootRef={root}
      onSignIn={account.signIn}
      onSignOut={account.signOut}
      onSignOutEverywhere={account.signOutEverywhere}
    />
  );
}
