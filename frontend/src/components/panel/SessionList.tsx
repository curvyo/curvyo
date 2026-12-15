// The Sessions disclosure of the Account block, browser and desktop (`specs/yccg-cloud/ux-notes.md`
// 16.5, 16.10): a closed row with the count, the account's live sign-ins as rows with their kind
// and days, and Sign out on each row but this device's. Every sentence is Rust's
// (`account_app_text`); the rules are `lib/accountApp.ts`.

import { ChevronDown, ChevronRight, Globe, LoaderCircle, LogOut, Monitor } from "lucide-react";
import { useEffect, useId, useMemo, useRef, useState } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { GLYPH, TEXT_LINK_CLASS } from "@/components/ui/looks";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { type SessionsApi, type SessionsPort, useSessions } from "@/hooks/useSessions";
import { SESSIONS_SHOWN, SHOW_ALL_FOCUS } from "@/lib/accountApp";
import { accountAppTexts, accountTexts } from "@/lib/accountText";
import {
  account_revoke_name,
  account_session_kind,
  account_session_line,
  account_session_name,
  account_sessions_name,
  devices_text,
  membership_word,
} from "@/wasm-bindings/curvyo_editor_wasm.js";
import { isTauri } from "@/platform/host";
import { delayedFlag } from "@/lib/delayedFlag";
import { browserSessions, desktopSessions } from "@/lib/sessionsPort";

/** The local time zone in seconds east of UTC, passed to Rust for the days. */
function zoneSeconds(): number {
  return -new Date().getTimezoneOffset() * 60;
}

/** The rows of an opened list; `view` is the hook's, a test's own. */
export function SessionRows({
  view,
  now,
  focusRef,
}: {
  view: SessionsApi;
  /** Unix seconds now, for "today" and "yesterday". */
  now: number;
  focusRef?: (id: string, node: HTMLButtonElement | null) => void;
}) {
  const text = accountAppTexts();
  const rows = view.rows ?? [];
  const shown = view.all ? rows : rows.slice(0, SESSIONS_SHOWN);
  const offset = zoneSeconds();
  return (
    <>
      <ul aria-label={text.sessions} className="flex flex-col">
        {shown.map((row) => (
          <li
            key={row.id}
            aria-label={account_session_name(row.app, row.created, row.lastUse, now, offset, row.current)}
            aria-busy={view.busy === row.id || undefined}
            className="flex min-h-[40px] items-center gap-2 py-1 pointer-coarse:min-h-[44px]"
          >
            {row.app ? (
              <Monitor {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" aria-hidden />
            ) : (
              <Globe {...GLYPH} className="shrink-0 text-[var(--toolbar-icon)]" aria-hidden />
            )}
            <div className="flex min-w-0 flex-1 flex-col text-left">
              <p className="truncate text-sm text-[var(--toolbar-icon)]">
                {account_session_kind(row.app)}
                {row.current ? (
                  <>
                    {" "}
                    <span className={MUTED}>{membership_word("this-device")}</span>
                  </>
                ) : null}
              </p>
              <p className={MUTED}>{account_session_line(row.created, row.lastUse, now, offset, row.current)}</p>
            </div>
            {row.current ? (
              <span aria-hidden className="w-7 shrink-0" />
            ) : (
              <Tooltip side="left" content={text.revokeTooltip}>
                <button
                  ref={(node) => focusRef?.(row.id, node)}
                  type="button"
                  aria-label={account_revoke_name(row.app, row.created, offset)}
                  aria-disabled={view.busy !== null || undefined}
                  data-session-sign-out={row.id}
                  className="flex h-6 w-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none hover:bg-[color-mix(in_srgb,var(--toolbar-icon)_12%,transparent)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9 pointer-coarse:w-9"
                  onClick={() => {
                    if (view.busy === null) {
                      view.revoke(row.id);
                    }
                  }}
                >
                  {view.busy === row.id ? <LoaderCircle {...GLYPH} className="motion-safe:animate-spin" /> : <LogOut {...GLYPH} />}
                </button>
              </Tooltip>
            )}
          </li>
        ))}
      </ul>
      {!view.all && rows.length > SESSIONS_SHOWN ? (
        <button
          ref={(node) => focusRef?.(SHOW_ALL_FOCUS, node)}
          type="button"
          className={`${TEXT_LINK_CLASS} self-start text-xs`}
          onClick={view.showAll}
        >
          {text.showAll}
        </button>
      ) : null}
    </>
  );
}

/** The disclosure of the account's sessions, closed each time the block mounts. */
export function SessionsSection({ address, ended }: { address: string; ended: () => void }) {
  const port: SessionsPort = useMemo(() => (isTauri ? desktopSessions(address) : browserSessions), [address]);
  const view = useSessions(port, ended);
  const text = accountAppTexts();
  const list = useId();
  const head = useRef<HTMLButtonElement>(null);
  const buttons = useRef(new Map<string, HTMLButtonElement>());
  const { focus, settleFocus } = view;
  useEffect(() => {
    if (focus === undefined) {
      return;
    }
    // After a revoke or "Show all": the row's button, else the disclosure row.
    (focus === "" ? head.current : (buttons.current.get(focus) ?? head.current))?.focus();
    settleFocus();
  }, [focus, settleFocus, view.rows]);
  // The spinner replaces the chevron only after 500 ms (16.5).
  const [spinning, setSpinning] = useState(false);
  const loading = view.loading && view.rows === null;
  useEffect(() => {
    const flag = delayedFlag(setSpinning, {
      setTimeout: (run, ms) => window.setTimeout(run, ms),
      clearTimeout: (id) => window.clearTimeout(id),
    });
    flag.update(loading);
    return () => flag.dispose();
  }, [loading]);
  const count = view.rows?.length;
  const Chevron = view.open ? ChevronDown : ChevronRight;
  return (
    <div className="flex flex-col gap-1">
      <button
        ref={head}
        type="button"
        aria-expanded={view.open}
        aria-controls={list}
        aria-label={count === undefined ? text.sessions : account_sessions_name(count)}
        className="flex min-h-[28px] items-center gap-2 rounded-[5px] text-sm text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:min-h-9"
        onClick={view.toggle}
      >
        {spinning && loading ? (
          <LoaderCircle {...GLYPH} className="shrink-0 motion-safe:animate-spin" aria-hidden />
        ) : (
          <Chevron {...GLYPH} className="shrink-0" aria-hidden />
        )}
        <span className="flex-1 text-left">{text.sessions}</span>
        {count === undefined ? null : <span className={`${MUTED} pr-1`}>{count}</span>}
      </button>
      <div id={list} hidden={!view.open} className="flex flex-col gap-1">
        {view.open && view.rows !== null ? (
          <SessionRows
            view={view}
            now={view.now}
            focusRef={(id, node) => {
              if (node === null) {
                buttons.current.delete(id);
              } else {
                buttons.current.set(id, node);
              }
            }}
          />
        ) : null}
        {view.open && view.alert !== null ? (
          <AlertLine>{view.alert === "offline" ? devices_text("not-connected") : accountTexts().signOutFailed}</AlertLine>
        ) : null}
      </div>
    </div>
  );
}
