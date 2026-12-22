// Start in this browser in the Account block's slot (`specs/yccg-cloud/ux-notes.md` 19, criterion
// 133): the button, the inline confirm in its place, "Starting...", the line of what did not work,
// and the recovery code offered right after it. Every word is Rust's; the state is `useStartHere`.

import { Globe } from "lucide-react";
import { useEffect, useRef } from "react";

import { LinkConfirm } from "@/components/panel/LinkRow";
import { RecoveryCodeForm } from "@/components/panel/RecoveryCodeBlock";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import type { RecoveryApi } from "@/hooks/useRecoveryCode";
import type { StartHereApi } from "@/hooks/useStartHere";
import { startHereTexts } from "@/lib/startHereText";
import { startOverTexts } from "@/lib/startOverText";
import { start_here_confirm } from "@/wasm-bindings/curvyo_editor_wasm.js";

export function StartHereForm({ startHere, recovery }: { startHere: StartHereApi; recovery?: RecoveryApi }) {
  const button = useRef<HTMLButtonElement>(null);
  const action = useRef<HTMLButtonElement>(null);
  const { show } = startHere;
  const was = useRef(show);
  useEffect(() => {
    // Escape and Cancel put the focus back on the button (the confirm unmounted under it).
    if (was.current === "confirm" && show === "button") {
      button.current?.focus();
    }
    was.current = show;
  }, [show]);
  // Runs after the confirm's own focus on its Cancel, also when the confirm is mounted anew.
  const { toAction, actionFocused } = startHere;
  useEffect(() => {
    if (toAction && show === "confirm") {
      action.current?.focus();
      actionFocused();
    }
  }, [toAction, show, actionFocused]);
  if (show === "none") {
    return null;
  }
  if (show === "code") {
    return recovery ? <RecoveryCodeForm recovery={recovery} /> : null;
  }
  const text = startHereTexts();
  if (show === "confirm") {
    return (
      <div className="flex flex-col gap-2">
        <LinkConfirm
          sentence={start_here_confirm(startHere.provider)}
          label={text.startHere}
          icon={Globe}
          actionRef={action}
          busy={startHere.busy}
          onCancel={startHere.cancel}
          onAct={startHere.start}
        />
        {startHere.refused !== "" ? <AlertLine>{startHere.refused}</AlertLine> : null}
      </div>
    );
  }
  const starting = show === "starting";
  const said = startHere.tabReason || text.tooltip;
  return (
    <div className="flex flex-col gap-1">
      <Button
        icon={Globe}
        ref={button}
        data-start-here=""
        className="w-full min-w-0 justify-start"
        busy={starting}
        aria-disabled={starting || startHere.tabReason !== "" || undefined}
        tooltip={said}
        aria-description={said}
        onClick={() => {
          if (!starting && startHere.tabReason === "") {
            startHere.press();
          }
        }}
      >
        {starting ? startOverTexts().starting : text.startHere}
      </Button>
      {startHere.line !== "" && !starting ? <AlertLine>{startHere.line}</AlertLine> : null}
    </div>
  );
}
