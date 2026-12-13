// The Workspace block's server storage lines and "Delete from server" (`specs/yccg-cloud`
// ux-notes 7.1 to 7.5, criteria 11, 12 and 16): the 90 percent line, the full and cannot-store
// alerts, the greyed or live button with its Inline confirm, "Deleting...", and the alert of a
// device that learns the room was deleted. Every sentence is the session's or Rust's.

import { Check, Trash2, X } from "lucide-react";
import { type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import type { WorkspaceDeleteView, WorkspaceStorageView } from "@/hooks/useCollaboration";
import type { ServerDeleteApi } from "@/hooks/useServerDelete";
import { guardPassed } from "@/lib/serverDelete";
import { ignoredKey } from "@/lib/sendArm";
import { cloud_storage_texts_json } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The pair of an Inline confirm: equal width, 118 px each (design system, ui-elements §1). */
export const EQUAL = "w-[118px]";

interface StorageWords {
  button: string;
  confirm: string;
  cancel: string;
  deleting: string;
  ok: string;
}

function words(): StorageWords {
  return JSON.parse(cloud_storage_texts_json()) as StorageWords;
}

/** The line from 90 percent (`role="status"`) and the alert of a refused write: full, or the
 * server cannot store. Nothing below 90 percent: the use is the state word's tooltip. */
export function ServerStorageLines({ storage }: { storage: WorkspaceStorageView | undefined }) {
  return (
    <>
      {storage?.line ? (
        <p role="status" aria-live="polite" className={MUTED}>
          {storage.line}
        </p>
      ) : null}
      {storage?.alert ? <AlertLine>{storage.alert}</AlertLine> : null}
    </>
  );
}

/** The alert of a device that learns the server deleted the room, with OK; the same block
 * wherever it is shown (ux-notes 7.5). */
export function DeletedAlert({ alert, onOk }: { alert: string; onOk: () => void }) {
  // A notice never takes the focus (`0096` 7.2): OK is the block's only Tab stop.
  return (
    <div className="flex flex-col gap-2">
      <AlertLine>{alert}</AlertLine>
      <div className="flex gap-2">
        <Button icon={Check} onClick={onOk}>
          {words().ok}
        </Button>
      </div>
    </div>
  );
}

/** The Inline confirm, destructive variant, in the button's place: Cancel focused, Delete
 * ignoring presses for 400 ms and a held key, Escape and Cancel close it. */
function DeleteConfirm({ sentence, onCancel, onDelete }: { sentence: string; onCancel: () => void; onDelete: () => void }) {
  const cancel = useRef<HTMLButtonElement>(null);
  const opened = useRef(Number.POSITIVE_INFINITY);
  useEffect(() => {
    opened.current = performance.now();
    cancel.current?.focus();
  }, []);
  const text = words();
  return (
    <div
      role="group"
      aria-label={sentence}
      className="flex flex-col gap-2"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onCancel();
        }
      }}
    >
      <p className="text-xs leading-4 text-[var(--toolbar-icon)]">{sentence}</p>
      <div className="flex flex-wrap gap-2">
        <Button icon={X} ref={cancel} className={EQUAL} onClick={onCancel}>
          {text.cancel}
        </Button>
        <Button
          variant="destructive"
          icon={Trash2}
          className={EQUAL}
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={() => {
            if (guardPassed(opened.current, performance.now())) {
              onDelete();
            }
          }}
        >
          {text.confirm}
        </Button>
      </div>
    </div>
  );
}

/**
 * "Delete from server", the Workspace block's last control: an outline button, greyed with its
 * reason for a member who is no admin; pressed, the confirm replaces it; then "Deleting..." and,
 * if the server does not answer or cannot store it, the failure with Try again.
 */
export function ServerDeleteControl({
  api,
  delete: del,
  buttonRef,
  tryAgain,
}: {
  api: ServerDeleteApi;
  delete: WorkspaceDeleteView;
  buttonRef: RefObject<HTMLButtonElement | null>;
  /** The Share tab's Try again icon button, wired to `api.request`. */
  tryAgain: ReactNode;
}) {
  const text = words();
  const { state } = api;
  const wasConfirming = useRef(false);
  useEffect(() => {
    // Escape and Cancel put the focus back on the button.
    if (state.phase === "idle" && wasConfirming.current) {
      buttonRef.current?.focus();
    }
    wasConfirming.current = state.phase === "confirming";
  }, [state.phase, buttonRef]);

  const deletingLine = useRef<HTMLParagraphElement>(null);
  const failedRow = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    // The confirm unmounted under the focus: "Deleting..." takes it, Try again after a failure.
    if (state.phase === "deleting") {
      deletingLine.current?.focus();
    } else if (state.phase === "failed") {
      failedRow.current?.querySelector("button")?.focus();
    }
  }, [state.phase]);

  if (state.phase === "deleting") {
    return (
      <p ref={deletingLine} tabIndex={-1} role="status" aria-live="polite" className={`${MUTED} outline-none`}>
        {text.deleting}
      </p>
    );
  }
  if (state.phase === "failed") {
    return (
      <div ref={failedRow} className="flex items-start gap-2">
        <AlertLine className="min-w-0 flex-1">{state.error}</AlertLine>
        {tryAgain}
      </div>
    );
  }
  if (state.phase === "confirming") {
    return (
      <div className="flex flex-col gap-2">
        <DeleteConfirm sentence={del.sentence} onCancel={api.cancel} onDelete={api.request} />
        {state.error ? <AlertLine>{state.error}</AlertLine> : null}
      </div>
    );
  }
  const button = (
    <Button
      icon={Trash2}
      ref={buttonRef}
      aria-disabled={!del.admin}
      aria-description={del.admin ? undefined : del.blocker}
      onClick={() => {
        if (del.admin) {
          api.open();
        }
      }}
    >
      {text.button}
    </Button>
  );
  return del.admin ? (
    button
  ) : (
    <Tooltip side="left" content={del.blocker}>
      {button}
    </Tooltip>
  );
}
