// "Change address..." as an inline form (`specs/yccg-cloud/ux-notes.md` 3.3): the old address, what
// will be rewritten, the new address, Cancel and Change. While the same-cloud check runs the form
// is read-only; Cancel stays operable and aborts it with nothing written.

import { Check, X } from "lucide-react";
import { useId, useState } from "react";

import { FIELD, MUTED } from "@/components/panel/devicesUi";
import { TryAgain } from "@/components/panel/WorkspaceShareBlock";
import { Button } from "@/components/ui/button";
import { FORM_BORDER, FORM_BOX } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import type { AddressChangeApi, ChangeForm } from "@/hooks/useAddressChange";
import { cutMiddle } from "@/lib/cutMiddle";

/** What the form calls: the check and the close. */
export type ChangeAddressActions = Pick<AddressChangeApi, "submit" | "cancel">;

export function ChangeAddressForm({
  form,
  address,
  submitLabel = "Change",
  initial = "",
}: {
  form: ChangeForm;
  address: ChangeAddressActions;
  submitLabel?: string;
  /** The text the field starts with (the page origin in a browser served by a cloud). */
  initial?: string;
}) {
  const [text, setText] = useState(form.text || initial);
  const id = useId();
  const checking = form.checking !== "";
  const submit = () => {
    if (!checking) {
      address.submit(text);
    }
  };
  return (
    <div
      role="group"
      aria-label="Change address"
      aria-describedby={`${id}-old ${id}-used`}
      aria-busy={checking || undefined}
      // The inline form box of `docs/ui-elements.md` (the panel's width instead of a New form's).
      className={FORM_BOX.replace("w-[244px]", "w-full").replace("gap-1", "gap-2")}
      style={FORM_BORDER}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          address.cancel();
        }
      }}
    >
      <div className="flex flex-col gap-1">
        <span className="text-xs text-[var(--toolbar-icon)]">Old address</span>
        <p id={`${id}-old`} title={form.old} className="font-mono text-xs text-[var(--panel-muted-fg)]">
          {cutMiddle(form.old)}
        </p>
      </div>
      {form.usedBy ? (
        <p id={`${id}-used`} className={MUTED}>
          {form.usedBy}
        </p>
      ) : null}
      <div className="flex flex-col gap-1">
        <label htmlFor={id} className="text-xs text-[var(--toolbar-icon)]">
          New address
        </label>
        <input
          id={id}
          className={`${FIELD} font-mono text-xs`}
          value={text}
          placeholder="Server address"
          autoComplete="off"
          spellCheck={false}
          // The form opens on its field, as a form box does (`docs/ui-elements.md` §17).
          autoFocus
          // A prefilled address starts selected, so typing replaces it (ux-notes 3.3, 3.6).
          onFocus={(event) => {
            if (initial !== "" && event.currentTarget.value === initial) {
              event.currentTarget.select();
            }
          }}
          readOnly={checking}
          aria-invalid={form.problem !== ""}
          aria-describedby={form.problem ? `${id}-problem` : undefined}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") {
              event.preventDefault();
              submit();
            }
          }}
        />
        {form.problem ? (
          <div className="flex items-start gap-2">
            <div className="min-w-0 flex-1">
              <AlertLine id={`${id}-problem`}>{form.problem}</AlertLine>
            </div>
            {form.retry ? <TryAgain onPress={submit} /> : null}
          </div>
        ) : null}
      </div>
      {checking ? (
        <p role="status" aria-live="polite" className={MUTED}>
          {form.checking}
        </p>
      ) : null}
      <div className="flex gap-2">
        <Button icon={X} className="min-w-0 flex-1" onClick={address.cancel}>
          Cancel
        </Button>
        <Button variant="primary" icon={Check} className="min-w-0 flex-1" aria-disabled={checking} onClick={submit}>
          {submitLabel}
        </Button>
      </div>
    </div>
  );
}
