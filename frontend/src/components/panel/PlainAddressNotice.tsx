// The standing notice of a stored plain address (`specs/yccg-cloud/ux-notes.md` 3.2): T2, the
// address it means, and "Change address..." which opens the inline form in its place. It is a
// state, not a message: nothing dismisses it, only a changed address removes it.

import { PencilLine } from "lucide-react";
import { useEffect, useRef } from "react";

import { ChangeAddressForm } from "@/components/panel/ChangeAddressForm";
import { MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { addressTexts, type AddressChangeApi } from "@/hooks/useAddressChange";
import { focusAfterForm } from "@/lib/changeFocus";
import { cutMiddle } from "@/lib/cutMiddle";

export function PlainAddressNotice({
  scope,
  address,
  shown,
}: {
  scope: "group" | "workspace";
  address: AddressChangeApi;
  /** The stored address in its shown form, `ws://192.168.1.20:8787` in full. */
  shown: string;
}) {
  const form = address.form?.scope === scope ? address.form : null;
  // Escape and Cancel give the focus back to the button that opened the form (ux-notes 3.3). A
  // change that went through removes this notice; the block that stays moves the focus on.
  const button = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    if (focusAfterForm(wasOpen.current, form !== null, true) === "change-button") {
      button.current?.focus();
    }
    wasOpen.current = form !== null;
  });
  return (
    <div className="flex flex-col gap-2">
      <AlertLine>{addressTexts().mustChange}</AlertLine>
      {form ? null : (
        <>
          <p className={`${MUTED} font-mono`} title={shown}>
            {cutMiddle(shown)}
          </p>
          <div>
            <Button ref={button} icon={PencilLine} onClick={() => address.open(scope)}>
              Change address…
            </Button>
          </div>
        </>
      )}
      {form ? <ChangeAddressForm form={form} address={address} /> : null}
    </div>
  );
}
