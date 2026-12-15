// Delete my account in the Account block (`specs/yccg-cloud/ux-notes.md` 15.6, criterion 36): the
// destructive button, the typed-name confirm with the sentence naming the rooms and bytes, the
// unsaved-changes check and fresh sign-in behind "Sign in and delete", and the alert of an
// outcome that deleted nothing. Every sentence is Rust's (`account_text`).

import { Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { TypedNameConfirm } from "@/components/ui/typed-name-confirm";
import type { AccountView } from "@/hooks/useAccount";
import { accountTexts, deleteAlertText } from "@/lib/accountText";
import {
  account_delete_confirm,
  account_type_to_confirm,
  account_type_to_confirm_reason,
  devices_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The signed-in block's last control: 16 px under Sign out, full width. */
export function DeleteAccountForm({
  view,
  onDelete,
}: {
  view: AccountView;
  onDelete: (name: string, refocus: () => void) => void;
}) {
  const text = accountTexts();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  const busy = view.deleting;
  useEffect(() => {
    // Escape and Cancel put the focus back on the button (the confirm unmounted under it), and so
    // does an outcome that deleted nothing.
    if (wasOpen.current && !open) {
      button.current?.focus();
    }
    wasOpen.current = open;
  }, [open]);
  const alert = view.deleteAlert;
  const wasBusy = useRef(false);
  useEffect(() => {
    // A start that came back with an alert: the confirm closes, the button takes the focus.
    if (wasBusy.current && !busy && alert !== null) {
      setOpen(false);
    }
    wasBusy.current = busy;
  }, [busy, alert]);
  const me = view.me;
  if (!me.signedIn) {
    return null;
  }
  const usage = view.usage;
  const known = usage !== null;
  return (
    <div className="mt-2 flex flex-col gap-2">
      {open && known ? (
        <TypedNameConfirm
          sentence={account_delete_confirm(view.name, usage.rooms, usage.bytes)}
          label={account_type_to_confirm(view.name)}
          reason={account_type_to_confirm_reason(view.name)}
          name={view.name}
          actionLabel={text.signInAndDelete}
          actionIcon={Trash2}
          cancelLabel={text.cancel}
          busy={busy}
          onCancel={() => setOpen(false)}
          onAct={() => onDelete(me.name, () => button.current?.focus())}
        />
      ) : (
        <Button
          variant="destructive"
          icon={Trash2}
          ref={button}
          className="w-full min-w-0 justify-start"
          data-account-delete=""
          aria-disabled={!known || undefined}
          aria-description={known ? undefined : devices_text("not-connected")}
          tooltip={known ? undefined : devices_text("not-connected")}
          onClick={() => {
            if (known) {
              setOpen(true);
            }
          }}
        >
          {text.deleteMyAccount}
        </Button>
      )}
      {alert !== null && !open ? <AlertLine>{deleteAlertText(alert, me.provider)}</AlertLine> : null}
    </div>
  );
}
