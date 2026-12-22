// Link to my account in the Account block (`specs/yccg-cloud/ux-notes.md` 15.2, criterion 30):
// the outline button (greyed with its reason for a member who is no admin), the Inline confirm
// in its start variant, "Linking..." and the alert of an answer that is not `done`. Every
// sentence is `account_text`'s; the rules are `lib/linkAccount.ts`.

import { Link2, type LucideIcon, X } from "lucide-react";
import { type Ref, useEffect, useRef } from "react";

import { OnceAlert } from "@/components/panel/CloudAccessLines";
import { EQUAL } from "@/components/panel/ServerDelete";
import { TryAgain } from "@/components/panel/WorkspaceShareBlock";
import { Button } from "@/components/ui/button";
import { Tooltip } from "@/components/ui/tooltip";
import type { LinkApi } from "@/hooks/useLinkAccount";
import { accountTexts, linkAlertText } from "@/lib/accountText";
import { linkButtonShown, linkGuardPassed, offersTryAgain } from "@/lib/linkAccount";
import { ignoredKey } from "@/lib/sendArm";
import { account_link_confirm } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The Inline confirm, start variant (accent look), of Link to my account and Start in this
 * browser: Cancel focused, the action ignoring presses for 400 ms and a held key; Escape and Cancel
 * close it, but not while the action is `busy`. */
export function LinkConfirm({
  sentence,
  label,
  icon,
  className,
  actionRef,
  busy = false,
  onCancel,
  onAct,
}: {
  sentence: string;
  label: string;
  icon: LucideIcon;
  /** The action's width; without one it is sized to its label. */
  className?: string;
  actionRef?: Ref<HTMLButtonElement>;
  busy?: boolean;
  onCancel: () => void;
  onAct: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  const opened = useRef(Number.POSITIVE_INFINITY);
  useEffect(() => {
    opened.current = performance.now();
    cancel.current?.focus();
  }, []);
  const text = accountTexts();
  return (
    <div
      role="group"
      aria-label={sentence}
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          if (!busy) {
            onCancel();
          }
        }
      }}
    >
      <p className="text-xs leading-4 text-[var(--toolbar-icon)]">{sentence}</p>
      <div className="flex flex-wrap gap-2">
        <Button
          icon={X}
          ref={cancel}
          className="w-[76px]"
          aria-disabled={busy || undefined}
          onClick={() => {
            if (!busy) {
              onCancel();
            }
          }}
        >
          {text.cancel}
        </Button>
        <Button
          variant="primary"
          icon={icon}
          ref={actionRef}
          className={className}
          busy={busy}
          aria-disabled={busy || undefined}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={() => {
            if (!busy && linkGuardPassed(opened.current, performance.now())) {
              onAct();
            }
          }}
        >
          {label}
        </Button>
      </div>
    </div>
  );
}

/** The row under the provider line of a signed-in browser whose group is not the account's. */
export function LinkRow({ link, name }: { link: LinkApi; name: string }) {
  const text = accountTexts();
  const button = useRef<HTMLButtonElement>(null);
  const phase = link.state.phase;
  const was = useRef(phase);
  useEffect(() => {
    // Escape and Cancel put the focus back on the button (the confirm unmounted under it), and so
    // does an answer that is not `done` (a `done` unmounts the row).
    const answered = was.current === "linking" && link.state.alert !== null;
    if ((was.current === "confirm" || answered) && phase === "idle") {
      button.current?.focus();
    }
    was.current = phase;
  }, [phase, link.state.alert]);
  const alert = link.state.alert;
  // One polite region that exists empty and then changes, so "Linking..." is announced.
  const status = (
    <p role="status" aria-live="polite" className="sr-only">
      {phase === "linking" ? text.linking : ""}
    </p>
  );
  if (phase === "linking" || phase === "confirm") {
    return (
      <div className="flex flex-col items-stretch gap-1">
        {status}
        {phase === "confirm" ? (
          <LinkConfirm
            sentence={account_link_confirm(name)}
            label={text.link}
            icon={Link2}
            className={EQUAL}
            onCancel={link.cancel}
            onAct={link.confirm}
          />
        ) : null}
      </div>
    );
  }
  const member = !link.admin;
  const control = (
    <Button
      icon={Link2}
      ref={button}
      data-account-link=""
      aria-disabled={member || undefined}
      aria-description={member ? text.linkOnlyAdmin : undefined}
      onClick={() => {
        if (!member) {
          link.open();
        }
      }}
    >
      {text.linkToMyAccount}
    </Button>
  );
  return (
    <div className="flex flex-col items-start gap-1">
      {status}
      {!linkButtonShown(alert) ? null : member ? (
        <Tooltip side="left" content={text.linkOnlyAdmin}>
          {control}
        </Tooltip>
      ) : (
        control
      )}
      {alert !== null ? (
        <div className="flex w-full items-start gap-2">
          <OnceAlert id={`link-alert:${alert}`} className="min-w-0 flex-1">
            {linkAlertText(alert, link.accountHasNoGroup)}
          </OnceAlert>
          {offersTryAgain(alert) ? <TryAgain onPress={link.confirm} /> : null}
        </div>
      ) : null}
    </div>
  );
}

/** The state word "Linked" of the provider line, with criterion 30's sentence as its tooltip. */
export function LinkedWord() {
  const text = accountTexts();
  return (
    <>
      {" · "}
      <Tooltip side="left" content={text.linkedTooltip}>
        <span>{text.linkedWord}</span>
      </Tooltip>
    </>
  );
}
