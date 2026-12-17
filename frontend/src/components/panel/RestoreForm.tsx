// "Restore my devices" (`specs/yccg-cloud/ux-notes.md` 17.4, 17.5, 17.7): the form with the three
// ways, the progress and outcome lines, the honest text behind "I have none of these", and the
// line with "Use the recovery code" after a restore that was cut off. The Account block's row and
// My devices' entry open the same form.

import { ArchiveRestore, Check, KeyRound, KeySquare, MonitorSmartphone, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { RecoveryCodeField } from "@/components/panel/RecoveryCodeField";
import { focusSoon } from "@/lib/focusSoon";
import { TEXT_LINK_CLASS } from "@/components/ui/looks";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { StartOverForm } from "@/components/panel/StartOverForm";
import type { StartOverApi } from "@/hooks/useStartOver";
import type { KeyBackupApi } from "@/hooks/useKeyBackup";
import type { RestoreApi } from "@/hooks/useRestoreDevices";
import { recovery_code_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The row or button that opens the form. */
export function RestoreOpener({
  restore,
  where,
  reason = "",
}: {
  restore: RestoreApi;
  where: "account" | "devices";
  /** Why it is greyed (a server that cannot be used), or `""`: the entry never hides (17.1, 17.13). */
  reason?: string;
}) {
  const said = reason || recovery_code_text("restore-tooltip");
  return (
    <Tooltip side="top" content={said}>
      <Button
        icon={ArchiveRestore}
        data-restore-open={where}
        className={where === "account" ? "w-full" : "min-w-[176px]"}
        aria-disabled={reason !== ""}
        aria-description={said}
        onClick={() => {
          if (reason === "") {
            restore.open(where);
          }
        }}
      >
        {recovery_code_text("restore-my-devices")}
      </Button>
    </Tooltip>
  );
}

/** The form, in place of its opener. `joinFocus` moves the focus to Join's field. */
export function RestoreFormView({
  restore,
  backup,
  server,
  joinFocus,
  startOver,
}: {
  restore: RestoreApi;
  backup: KeyBackupApi;
  server: string;
  joinFocus: () => void;
  /** Start over under the honest text, in the Account block's instance only (ux-notes 17.7). */
  startOver?: StartOverApi;
}) {
  const form = restore.form;
  const honest = useRef<HTMLParagraphElement>(null);
  const field = useRef<HTMLTextAreaElement | null>(null);
  const shown = form?.honest === true;
  // Start over's confirm is open: it has its own Cancel, so this form's row of actions waits
  // (two Cancel buttons stacked, UX review b4b minor 1).
  const [confirming, setConfirming] = useState(false);
  useEffect(() => {
    if (shown) {
      honest.current?.focus();
    }
  }, [shown]);
  // An outcome line: the field takes the focus, Restore is the retry (ux-notes 17.5).
  const error = form?.error ?? "";
  useEffect(() => {
    if (error !== "") {
      field.current?.focus();
    }
  }, [error]);
  if (!form) {
    return null;
  }
  const busy = form.busy !== "";
  // Cancel and Escape: the focus goes back to the control that opened the form (ux-notes 17.4).
  const opener = form.codeOnly ? "[data-restore-again]" : `[data-restore-open="${form.where}"]`;
  const cancel = () => {
    if (!busy) {
      restore.cancel();
      focusSoon(opener);
    }
  };
  const progress = form.busy === "reading" ? recovery_code_text("reading") : form.busy === "adding" ? recovery_code_text("adding") : "";
  return (
    <div
      role="group"
      aria-label={recovery_code_text("restore-my-devices")}
      aria-busy={busy || undefined}
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape" && !busy) {
          event.preventDefault();
          event.stopPropagation();
          cancel();
        }
      }}
    >
      <RecoveryCodeField
        label={recovery_code_text("code-field")}
        text={form.text}
        caret={form.caret}
        line={restore.field.line}
        invalid={form.error !== ""}
        readOnly={busy}
        onText={restore.setText}
        onEnter={restore.restore}
        fieldRef={field}
      />
      {progress ? (
        <p role="status" aria-live="polite" className={MUTED}>
          {progress}
        </p>
      ) : null}
      {form.error ? <AlertLine>{form.error}</AlertLine> : null}
      {form.codeOnly ? null : (
        <>
          {backup.available ? (
            <Button
              icon={KeyRound}
              className="w-full"
              aria-disabled={busy || backup.busy !== ""}
              onClick={() => {
                if (!busy && backup.busy === "") {
                  backup.restore(server);
                }
              }}
            >
              {recovery_code_text("use-passkey")}
            </Button>
          ) : null}
          <Tooltip side="top" content={recovery_code_text("device-code-tooltip")}>
            <Button
              icon={MonitorSmartphone}
              className="w-full"
              aria-disabled={busy}
              aria-description={recovery_code_text("device-code-tooltip")}
              onClick={joinFocus}
            >
              {recovery_code_text("device-code")}
            </Button>
          </Tooltip>
          {backup.busy ? (
            <p role="status" aria-live="polite" className={MUTED}>
              {backup.busy}
            </p>
          ) : null}
          {backup.message?.alert ? <AlertLine>{backup.message.text}</AlertLine> : null}
          {form.honest ? (
            <>
              <p
                ref={honest}
                tabIndex={-1}
                role="group"
                aria-label={recovery_code_text("honest")}
                className="text-xs text-[var(--toolbar-icon)] outline-none"
              >
                {recovery_code_text("honest")}
              </p>
              {form.where === "account" && startOver?.offered ? <StartOverForm startOver={startOver} onOpenChange={setConfirming} /> : null}
            </>
          ) : (
            <button type="button" className={`${TEXT_LINK_CLASS} self-start text-xs`} onClick={restore.noneOfThese}>
              {recovery_code_text("none-of-these")}
            </button>
          )}
        </>
      )}
      {confirming ? null : <div className="flex justify-between gap-2">
        <Button icon={X} aria-disabled={busy} onClick={cancel}>
          Cancel
        </Button>
        <Tooltip side="top" content={restore.field.reason}>
          <Button
            variant="primary"
            icon={Check}
            aria-disabled={busy || restore.field.reason !== ""}
            aria-description={restore.field.reason || undefined}
            onClick={restore.restore}
          >
            {recovery_code_text("restore")}
          </Button>
        </Tooltip>
      </div>}
    </div>
  );
}

/** The line and button after a restore that was cut off (ux-notes 17.5). */
export function PartlyArrived({ restore }: { restore: RestoreApi }) {
  if (!restore.partly) {
    return null;
  }
  return (
    <div className="flex flex-col gap-1">
      <p role="status" className={MUTED}>
        {recovery_code_text("partly")}
      </p>
      <Button icon={KeySquare} data-restore-again="" onClick={restore.openAgain}>
        {recovery_code_text("use-again")}
      </Button>
    </div>
  );
}
