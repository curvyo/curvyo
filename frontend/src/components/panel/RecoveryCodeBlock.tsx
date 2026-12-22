// The recovery code in My devices (`specs/yccg-cloud/ux-notes.md` 17.2, 17.3): the row under the
// device list, Make and New recovery code, and the two-step form. The words are Rust's; the code
// is shown in step 1 only and typed again in step 2.

import { ArrowLeft, ArrowRight, Check, Copy, Download, KeySquare, Unlink, X } from "lucide-react";
import { useEffect, useRef } from "react";

import { ARMED, ArmLines, BUTTON, MUTED, OUTLINE } from "@/components/panel/devicesUi";
import { RecoveryCodeField } from "@/components/panel/RecoveryCodeField";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { GLYPH } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { useArm } from "@/hooks/useArm";
import type { RecoveryApi } from "@/hooks/useRecoveryCode";
import { escapeMake } from "@/lib/recoveryCode";
import { fieldReading } from "@/lib/recoveryCodeField";
import { cloud_list_text, recovery_code_spelled, recovery_code_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The row under the device list while a code exists; not a device, no count, Remove only. */
export function RecoveryCodeRows({ recovery, removable = true }: { recovery: RecoveryApi; removable?: boolean }) {
  return (
    <>
      {recovery.rows.map((row) => (
        <RecoveryRow key={row.member} recovery={recovery} row={row} removable={removable} />
      ))}
      {recovery.alert ? <AlertLine>{recovery.alert}</AlertLine> : null}
    </>
  );
}

function RecoveryRow({
  recovery,
  row,
  removable,
}: {
  recovery: RecoveryApi;
  row: { member: string; line: string; name: string };
  /** Remove is offered (not on a deleted group, `groupActs`). */
  removable: boolean;
}) {
  const arm = useArm(`recovery:${row.member}`);
  return (
    <div role="group" aria-label={row.name} aria-busy={recovery.removing || undefined} className="flex min-h-[40px] items-center gap-2 py-1">
      <span aria-hidden className="w-4 shrink-0" />
      <KeySquare {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" />
      <div className="flex min-w-0 flex-1 flex-col text-left">
        <p className="truncate text-sm text-[var(--toolbar-icon)]">{recovery_code_text("row-label")}</p>
        <p className={MUTED}>{row.line}</p>
      </div>
      {removable ? (
      <span {...arm.zone} className="flex">
        <Tooltip side="left" content="Remove">
          <button
            {...arm.control}
            type="button"
            data-recovery-remove=""
            aria-label={recovery_code_text("remove")}
            aria-disabled={recovery.removing}
            className={`${BUTTON} w-7 ${arm.armed ? ARMED : `${OUTLINE} border-transparent`}`}
            onClick={() =>
              arm.press(() => {
                if (!recovery.removing) {
                  recovery.remove();
                }
                return "";
              })
            }
          >
            <Unlink {...GLYPH} />
          </button>
        </Tooltip>
      </span>
      ) : (
        <span aria-hidden className="w-7 shrink-0" />
      )}
      <ArmLines arm={arm} />
    </div>
  );
}

/** Make a recovery code or New recovery code; greyed with its reason. */
export function RecoveryCodeButton({ recovery, reasonId }: { recovery: RecoveryApi; reasonId: string }) {
  const grey = recovery.reason !== "" || recovery.removing;
  const label = recovery_code_text(recovery.rows.length > 0 ? "new" : "make");
  return (
    <Button
      icon={KeySquare}
      data-recovery-open=""
      className="w-[176px]"
      aria-disabled={grey}
      aria-describedby={recovery.reason ? reasonId : undefined}
      onClick={() => {
        if (!grey) {
          recovery.open();
        }
      }}
    >
      {label}
    </Button>
  );
}

/** Groups of the code display joined by hyphens, each a list item spelled for a screen reader. */
function codeGroups(groups: string[], first: number) {
  return groups.map((group, index) => (
    <span key={first + index}>
      {index > 0 ? <span aria-hidden>-</span> : null}
      <span role="listitem" aria-label={recovery_code_spelled(group)}>
        {group}
      </span>
    </span>
  ));
}

/** The two steps of the form (ux-notes 17.3). Right after Start in this browser it is an offer: step
 * 1 declines with Not now in place of Cancel (19.4). */
export function RecoveryCodeForm({ recovery }: { recovery: RecoveryApi }) {
  const form = recovery.form;
  const display = useRef<HTMLDivElement>(null);
  const step = form?.step;
  useEffect(() => {
    if (step === 1) {
      display.current?.focus();
    }
  }, [step]);
  if (!form) {
    return null;
  }
  const groups = form.code.split("-");
  const reading = form.step === 2 ? fieldReading(form.typed) : { line: "", reason: "" };
  const ready = form.step === 2 && !form.saving && reading.reason === "";
  // Save code's greyed reason: the field's own (too few, too many, not a code).
  const saveReason = form.step === 2 && !form.saving ? reading.reason : "";
  return (
    <div
      role="group"
      aria-label={recovery_code_text("make")}
      aria-busy={form.saving || undefined}
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          if (escapeMake(form) === null) {
            recovery.cancel();
          } else {
            recovery.back();
          }
        }
      }}
    >
      {form.step === 1 ? (
        <>
          <span className="text-xs text-[var(--toolbar-icon)]">{recovery_code_text("row-label")}</span>
          {/* Two lines in the panel, 17 then 12 characters with the break in place of the third
              hyphen; one line where the panel is wider than the whole code (ux-notes 17.3). */}
          <div className="@container">
            <div
              ref={display}
              role="list"
              tabIndex={-1}
              aria-label={recovery_code_text("row-label")}
              className="flex select-all flex-wrap justify-center rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_25%,transparent)] p-2 font-mono text-sm font-semibold tracking-[0.08em] text-[var(--toolbar-icon)] outline-none"
            >
              <span className="whitespace-nowrap">{codeGroups(groups.slice(0, 3), 0)}</span>
              <span aria-hidden className="hidden @[19.5rem]:inline">
                -
              </span>
              <span className="whitespace-nowrap">{codeGroups(groups.slice(3), 3)}</span>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <Tooltip side="top" content={recovery_code_text("copy")}>
              <IconButton aria-label={recovery_code_text("copy")} icon={form.copied ? Check : Copy} onClick={recovery.copy} />
            </Tooltip>
            <span role="status" className="sr-only">
              {form.copied ? recovery_code_text("copied") : ""}
            </span>
            <Button icon={Download} onClick={recovery.saveFile}>
              {recovery_code_text("save-file")}
            </Button>
          </div>
          <p className="text-xs text-[var(--toolbar-icon)]">
            {recovery_code_text("holder")}
            {form.replaces ? ` ${recovery_code_text("old-stops")}` : ""}
          </p>
          <div className="flex justify-between gap-2">
            <Button icon={X} onClick={recovery.cancel}>
              {form.where === "account" ? cloud_list_text("not-now") : "Cancel"}
            </Button>
            <Button variant="primary" icon={ArrowRight} onClick={recovery.next}>
              {recovery_code_text("next")}
            </Button>
          </div>
        </>
      ) : (
        <>
          <RecoveryCodeField
            label={recovery_code_text("type-field")}
            text={form.typed}
            caret={form.caret}
            line={reading.line}
            invalid={form.error !== ""}
            readOnly={form.saving}
            onText={recovery.setTyped}
            onEnter={() => {
              if (ready) {
                recovery.save();
              }
            }}
          />
          {form.saving ? (
            <p role="status" aria-live="polite" className={MUTED}>
              {recovery_code_text("saving")}
            </p>
          ) : null}
          {form.error ? <AlertLine>{form.error}</AlertLine> : null}
          <div className="flex justify-between gap-2">
            <Button icon={ArrowLeft} onClick={recovery.back} aria-disabled={form.saving}>
              {recovery_code_text("back")}
            </Button>
            <Tooltip side="top" content={saveReason}>
              <Button
                variant="primary"
                icon={Check}
                aria-disabled={!ready}
                aria-description={saveReason || undefined}
                onClick={() => {
                  if (ready) {
                    recovery.save();
                  }
                }}
              >
                {recovery_code_text("save")}
              </Button>
            </Tooltip>
          </div>
        </>
      )}
    </div>
  );
}
