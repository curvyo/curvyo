// One account's details under its row (`specs/yccg-cloud/ux-notes.md` 15.8): the quota, Disable
// or Enable, and Delete, with the Inline confirm of Disable (the room table first) and the
// typed-name confirm of Delete. Every sentence is Rust's; the rules are `lib/cloudAdminView.ts`.

import { Trash2, UserCheck, UserX, X } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";

import { RoomImpactTable } from "@/components/admin/RoomImpactTable";
import { FORM_BOX } from "@/components/admin/adminUi";
import { TryAgain } from "@/components/panel/WorkspaceShareBlock";
import { Button } from "@/components/ui/button";
import { NumberField } from "@/components/ui/number-field";
import { Tooltip } from "@/components/ui/tooltip";
import { AlertLine } from "@/components/ui/notice";
import { TypedNameConfirm } from "@/components/ui/typed-name-confirm";
import type { AdminApi } from "@/hooks/useCloudAdmin";
import { TYPED_GUARD_MS } from "@/lib/accountDelete";
import {
  ACCOUNT_PATH,
  type Account,
  type Room,
  accountBody,
  readOk,
  readRooms,
  roomsPath,
} from "@/lib/cloudAdmin";
import { adminTexts, refusalText } from "@/lib/cloudAdminText";
import { editingAfter, focusAfter, gbText, quotaCommit, refusalKey, roomTotals } from "@/lib/cloudAdminView";
import { ignoredKey } from "@/lib/sendArm";
import {
  account_shown_name,
  cloud_admin_delete_confirm,
  cloud_admin_delete_failed,
  cloud_admin_disable_confirm,
  cloud_admin_disable_failed,
  cloud_admin_type_to_delete,
  cloud_admin_type_to_delete_reason,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

type Phase = "idle" | "disable" | "disabling" | "disable-failed" | "delete" | "deleting";

/** Where the focus goes once an act has changed what is there. */
type Focus = ReturnType<typeof focusAfter> | null;

/** The rooms of the account for a confirm's table: read when the confirm opens. */
function useRooms(api: AdminApi, account: Account, wanted: boolean): readonly Room[] | null {
  const [rooms, setRooms] = useState<readonly Room[] | null>(null);
  const { call } = api;
  const id = account.id;
  useEffect(() => {
    if (!wanted) {
      setRooms(null);
      return;
    }
    let live = true;
    void call(roomsPath(id), readRooms).then((r) => {
      if (live) {
        setRooms(r.kind === "ok" ? r.value : []);
      }
    });
    return () => {
      live = false;
    };
  }, [wanted, id, call]);
  return rooms;
}

/** The Inline confirm, destructive variant (Cancel focused, the action ignoring presses for
 * 400 ms and a held key), with the room table between the sentence and the buttons. */
function DisableConfirm({
  sentence,
  table,
  busy,
  onCancel,
  onAct,
}: {
  sentence: string;
  table: ReactNode;
  busy: boolean;
  onCancel: () => void;
  onAct: () => void;
}) {
  const text = adminTexts();
  const cancel = useRef<HTMLButtonElement>(null);
  const opened = useRef(Number.POSITIVE_INFINITY);
  useEffect(() => {
    opened.current = performance.now();
    cancel.current?.focus();
  }, []);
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
      {table}
      <div className="flex flex-wrap gap-2">
        <Button icon={X} ref={cancel} className="w-[118px]" onClick={onCancel}>
          {text.cancel}
        </Button>
        <Button
          variant="destructive"
          icon={UserX}
          busy={busy}
          className="w-[118px]"
          onKeyDown={(event) => {
            if (ignoredKey(event.key, event.repeat)) {
              event.preventDefault();
            }
          }}
          onClick={() => {
            if (!busy && performance.now() - opened.current >= TYPED_GUARD_MS) {
              onAct();
            }
          }}
        >
          {text.disable}
        </Button>
      </div>
    </div>
  );
}

/** Disable or Delete on the admin's own row: greyed, with the reason (ux-notes 15, Proposal). */
function OwnRowButton({ icon, label, reason }: { icon: typeof Trash2; label: string; reason: string }) {
  return (
    <Tooltip side="bottom" content={reason}>
      <Button variant="destructive" icon={icon} aria-disabled aria-description={reason}>
        {label}
      </Button>
    </Tooltip>
  );
}

export function AccountDetails({
  account,
  api,
  quotaRef,
  onDeleted,
  onClose,
}: {
  account: Account;
  api: AdminApi;
  quotaRef: (element: HTMLInputElement | null) => void;
  /** The account is gone: the list drops it and the focus goes to the filter. */
  onDeleted: (id: string) => void;
  /** Escape in the details. */
  onClose: () => void;
}) {
  const text = adminTexts();
  const shown = account_shown_name(account.name);
  const [phase, setPhase] = useState<Phase>("idle");
  const [quota, setQuota] = useState(gbText(account.quota));
  const [line, setLine] = useState("");
  const rooms = useRooms(api, account, phase === "disable" || phase === "disabling" || phase === "disable-failed" || phase === "delete" || phase === "deleting");
  const disableButton = useRef<HTMLButtonElement>(null);
  const enableButton = useRef<HTMLButtonElement>(null);
  const deleteButton = useRef<HTMLButtonElement>(null);
  const focus = useRef<Focus>(null);
  const disabled = account.status !== "enabled";
  // A deletion that did not finish offers only Delete again (S4): Enable does nothing for it.
  const unfinished = account.status === "deleting";
  const { call, say, setAccounts } = api;

  // The quota field follows the list when nobody is typing in it.
  const typing = useRef(false);
  useEffect(() => {
    if (!typing.current) {
      setQuota(gbText(account.quota));
    }
  }, [account.quota]);

  // The focus goes to the control that is there after an act (ux-notes 15.8).
  useEffect(() => {
    if (focus.current === "enable" && disabled) {
      enableButton.current?.focus();
      focus.current = null;
    } else if (focus.current === "disable" && !disabled) {
      disableButton.current?.focus();
      focus.current = null;
    }
  }, [disabled, phase]);

  const closeConfirm = useCallback((to: "disable" | "delete") => {
    setPhase("idle");
    setLine("");
    // The confirm unmounted under the focus: it goes back to the button that opened it.
    window.setTimeout(() => (to === "disable" ? disableButton.current : deleteButton.current)?.focus(), 0);
  }, []);

  const commitQuota = async () => {
    const step = quotaCommit(quota, account.quota, true);
    if (step.kind === "same") {
      typing.current = editingAfter("same");
      setLine("");
      setQuota(gbText(account.quota));
      return;
    }
    if (step.kind === "error") {
      // The refusal stands beside what was typed (S6).
      typing.current = editingAfter("refused");
      setLine(text[step.key]);
      return;
    }
    const result = await call(ACCOUNT_PATH, readOk, accountBody(account.id, { action: "quota", quota: step.quota }));
    if (result.kind === "ok") {
      typing.current = editingAfter("saved");
      setLine("");
      setAccounts((now) => now?.map((a) => (a.id === account.id ? { ...a, quota: step.quota } : a)) ?? now);
      api.refresh();
      return;
    }
    typing.current = editingAfter("refused");
    const key = refusalKey(result, "enterSize");
    setLine(key === null ? "" : refusalText(key));
  };

  const act = async (action: "disable" | "enable") => {
    setPhase(action === "disable" ? "disabling" : "idle");
    if (action === "disable") {
      say(text.disabling);
    }
    const result = await call(ACCOUNT_PATH, readOk, accountBody(account.id, { action }));
    say("");
    if (result.kind === "ok") {
      focus.current = focusAfter(action === "disable" ? "disabled" : "enabled");
      setAccounts((now) => now?.map((a) => (a.id === account.id ? { ...a, status: action === "disable" ? "disabled" : "enabled" } : a)) ?? now);
      setPhase("idle");
      setLine("");
      api.refresh();
      return;
    }
    const key = refusalKey(result);
    if (action === "disable") {
      setLine(key === "notConnected" || key === null ? cloud_admin_disable_failed(shown) : refusalText(key));
      setPhase("disable-failed");
    } else if (key !== null) {
      setLine(refusalText(key));
    }
  };

  const remove = async () => {
    setPhase("deleting");
    say(text.deleting);
    const result = await call(ACCOUNT_PATH, readOk, accountBody(account.id, { action: "delete", name: account.name }));
    say("");
    if (result.kind === "ok") {
      onDeleted(account.id);
      return;
    }
    const key = refusalKey(result);
    // A failed delete says so (S5); "Could not save" is the settings'.
    setLine(key === "storeFailed" ? cloud_admin_delete_failed(shown) : key === null ? "" : refusalText(key));
    setPhase("delete");
    // The failed delete left the account `deleting`: read the list so its State cell says so now.
    api.refresh();
  };

  const table = rooms === null || rooms.length === 0 ? null : <RoomImpactTable name={shown} rooms={rooms} />;
  // The sentences count what the table under them lists (S2): the same answer.
  const totals = roomTotals(rooms, account);
  return (
    <div
      className={FORM_BOX}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !event.defaultPrevented) {
          event.preventDefault();
          onClose();
        }
      }}
    >
      {phase === "disable" || phase === "disabling" ? (
        <DisableConfirm
          sentence={cloud_admin_disable_confirm(shown, totals.count)}
          table={table}
          busy={phase === "disabling"}
          onCancel={() => closeConfirm("disable")}
          onAct={() => void act("disable")}
        />
      ) : phase === "delete" || phase === "deleting" ? (
        <TypedNameConfirm
          sentence={cloud_admin_delete_confirm(shown, totals.count, totals.bytes)}
          label={cloud_admin_type_to_delete(shown)}
          reason={cloud_admin_type_to_delete_reason(shown)}
          name={shown}
          actionLabel={text.delete}
          actionIcon={Trash2}
          cancelLabel={text.cancel}
          busy={phase === "deleting"}
          onCancel={() => closeConfirm("delete")}
          onAct={() => void remove()}
        >
          {table}
        </TypedNameConfirm>
      ) : (
        <div className="flex flex-wrap items-start gap-2">
          {unfinished ? null : (
            <>
          <NumberField
            label={text.quota}
            unit={text.gb}
            width={160}
            aria-label={text.quota}
            inputRef={quotaRef}
            value={quota}
            invalid={line !== ""}
            onChange={(event) => {
              typing.current = true;
              setQuota(event.target.value);
            }}
            onBlur={() => void commitQuota()}
            onKeyDown={(event) => {
              if (event.key === "Enter") {
                event.preventDefault();
                void commitQuota();
              } else if (event.key === "Escape" && line !== "") {
                // Escape puts the stored value back; the details close on the next one.
                event.preventDefault();
                event.stopPropagation();
                typing.current = editingAfter("escape");
                setLine("");
                setQuota(gbText(account.quota));
              }
            }}
          />
          {disabled ? (
            <Button icon={UserCheck} ref={enableButton} onClick={() => void act("enable")}>
              {text.enable}
            </Button>
          ) : account.own ? (
            <OwnRowButton icon={UserX} label={text.disable} reason={text.ownReason} />
          ) : (
            <Button
              variant="destructive"
              icon={UserX}
              ref={disableButton}
              onClick={() => {
                setLine("");
                setPhase("disable");
              }}
            >
              {text.disable}
            </Button>
          )}
            </>
          )}
          {account.own ? (
            <OwnRowButton icon={Trash2} label={text.delete} reason={text.ownReason} />
          ) : (
            <Button
              variant="destructive"
              icon={Trash2}
              ref={deleteButton}
              onClick={() => {
                setLine("");
                setPhase("delete");
              }}
            >
              {text.delete}
            </Button>
          )}
        </div>
      )}
      {phase === "disable-failed" ? (
        <div className="flex items-start gap-2">
          <AlertLine className="min-w-0 flex-1">{line}</AlertLine>
          <TryAgain onPress={() => void act("disable")} />
          <Button icon={X} onClick={() => closeConfirm("disable")}>
            {text.cancel}
          </Button>
        </div>
      ) : line !== "" ? (
        <AlertLine>{line}</AlertLine>
      ) : null}
    </div>
  );
}
