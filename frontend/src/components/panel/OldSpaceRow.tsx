// The Old cloud space row of the Account block (`specs/yccg-cloud/ux-notes.md` 17.8, criterion 32d):
// line 1 and Delete old cloud space, the numbers only in the tooltip and the accessible description,
// the typed-name confirm and the outcome line. Every word is Rust's.

import { Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { TypedNameConfirm } from "@/components/ui/typed-name-confirm";
import type { StartOverApi } from "@/hooks/useStartOver";
import { accountTexts } from "@/lib/accountText";
import { deleteOldConfirm, oldSpaceTooltip, startOverTexts } from "@/lib/startOverText";
import { account_type_to_confirm, account_type_to_confirm_reason } from "@/wasm-bindings/curvyo_editor_wasm.js";

export function OldSpaceRow({ startOver }: { startOver: StartOverApi }) {
  const old = startOver.old;
  const text = startOverTexts();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const action = useRef<HTMLButtonElement>(null);
  const wasOpen = useRef(false);
  useEffect(() => {
    // Escape and Cancel put the focus back on Delete old cloud space.
    if (wasOpen.current && !open) {
      button.current?.focus();
    }
    wasOpen.current = open;
  }, [open]);
  if (old === null) {
    return null;
  }
  const tooltip = oldSpaceTooltip(old);
  const refused = startOver.refused["delete-old"];
  return (
    <div role="group" aria-label={text.oldSpace} className="flex flex-col gap-2">
      {open ? (
        <>
          <TypedNameConfirm
            sentence={deleteOldConfirm(old)}
            label={account_type_to_confirm(startOver.name)}
            reason={account_type_to_confirm_reason(startOver.name)}
            name={startOver.name}
            actionLabel={accountTexts().signInAndDelete}
            actionIcon={Trash2}
            cancelLabel={accountTexts().cancel}
            actionRef={action}
            busy={startOver.busy["delete-old"]}
            onCancel={() => setOpen(false)}
            onAct={() => startOver.begin("delete-old", startOver.name, () => action.current?.focus())}
          />
          {refused !== "" ? <AlertLine>{refused}</AlertLine> : null}
        </>
      ) : (
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Tooltip side="top" content={tooltip}>
            <span className="text-sm text-[var(--toolbar-icon)]">{text.oldSpace}</span>
          </Tooltip>
          <Button
            variant="destructive"
            icon={Trash2}
            ref={button}
            data-old-space-delete=""
            tooltip={tooltip}
            aria-description={tooltip}
            onClick={() => setOpen(true)}
          >
            {text.deleteOldSpace}
          </Button>
        </div>
      )}
      {startOver.deleteAlert !== "" && !open ? <AlertLine>{startOver.deleteAlert}</AlertLine> : null}
    </div>
  );
}
