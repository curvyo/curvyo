// Start over with an empty cloud space in the Account block's Restore form (`specs/yccg-cloud/
// ux-notes.md` 17.7, criterion 32c): the destructive button under the honest text, the typed-name
// confirm with its sentence, and the sign-in behind "Sign in and start over". Every word is Rust's.

import { RotateCcw } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { TypedNameConfirm } from "@/components/ui/typed-name-confirm";
import type { StartOverApi } from "@/hooks/useStartOver";
import { accountTexts } from "@/lib/accountText";
import { startOverTexts } from "@/lib/startOverText";
import { account_type_to_confirm, account_type_to_confirm_reason } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The button and, in its place, the confirm. A refusal at the start stays under the confirm. */
export function StartOverForm({ startOver, onOpenChange }: { startOver: StartOverApi; onOpenChange?: (open: boolean) => void }) {
  const text = startOverTexts();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const action = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    onOpenChange?.(open);
  }, [open, onOpenChange]);
  useEffect(() => {
    // Escape and Cancel put the focus back on Start over (the confirm unmounted under it).
    if (wasOpen.current && !open) {
      button.current?.focus();
    }
    wasOpen.current = open;
  }, [open]);
  const refused = startOver.refused["start-over"];
  return (
    <div className="flex flex-col gap-2">
      {open ? (
        <>
          <TypedNameConfirm
            sentence={text.startOverConfirm}
            label={account_type_to_confirm(startOver.name)}
            reason={account_type_to_confirm_reason(startOver.name)}
            name={startOver.name}
            actionLabel={text.signInAndStartOver}
            actionIcon={RotateCcw}
            cancelLabel={accountTexts().cancel}
            actionRef={action}
            busy={startOver.busy["start-over"]}
            onCancel={() => setOpen(false)}
            onAct={() => startOver.begin("start-over", startOver.name, () => action.current?.focus())}
          />
          {refused !== "" ? <AlertLine>{refused}</AlertLine> : null}
        </>
      ) : (
        <Button
          variant="destructive"
          icon={RotateCcw}
          ref={button}
          className="h-auto min-h-7 w-full min-w-0 justify-start whitespace-normal! py-1 text-left pointer-coarse:h-auto pointer-coarse:min-h-9"
          data-start-over=""
          onClick={() => setOpen(true)}
        >
          {text.startOver}
        </Button>
      )}
    </div>
  );
}
