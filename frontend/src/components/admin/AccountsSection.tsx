// The Accounts section of the cloud admin view (`specs/yccg-cloud/ux-notes.md` 15.8): the filter,
// the table (newest sign-in first, only the rows in view above 200 accounts) and one row's details
// open at a time. The table is a real `table`; the arrow keys move between the names.

import { ChevronDown, ChevronRight } from "lucide-react";
import { Fragment, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

import { AccountDetails } from "@/components/admin/AccountDetails";
import { FRAME, HEADING, NUM, SECTION, TABLE, TD, TH } from "@/components/admin/adminUi";
import { SearchField } from "@/components/ui/search-field";
import { Tooltip } from "@/components/ui/tooltip";
import type { AdminApi } from "@/hooks/useCloudAdmin";
import { type Account } from "@/lib/cloudAdmin";
import { adminTexts } from "@/lib/cloudAdminText";
import {
  VIRTUAL_FROM,
  detailsAfterList,
  filterAccounts,
  focusAfter,
  rowStep,
  sortAccounts,
  stateOf,
  toggleDetails,
  windowRange,
} from "@/lib/cloudAdminView";
import {
  account_shown_name,
  cloud_admin_accounts_tooltip,
  cloud_admin_bytes_text,
  cloud_admin_details_name,
  cloud_admin_iso_day,
  cloud_admin_quota_text,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The height of the scrolling frame, px. */
const VIEWPORT = 420;
const OVERSCAN = 6;
const PAGE = 8;

function rowHeight(): number {
  return typeof window !== "undefined" && window.matchMedia?.("(pointer: coarse)").matches ? 40 : 32;
}

function StateCell({ account }: { account: Account }) {
  const text = adminTexts();
  const state = stateOf(account);
  if (state === "disabled" || state === "deleting") {
    return <span className="text-[var(--destructive)]">{state === "deleting" ? text.deletingWord : text.disabled}</span>;
  }
  return <>{state === "admin" ? text.admin : ""}</>;
}

export function AccountsSection({ api }: { api: AdminApi }) {
  const text = adminTexts();
  const [query, setQuery] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const filter = useRef<HTMLInputElement>(null);
  const frame = useRef<HTMLDivElement>(null);
  const quota = useRef<HTMLInputElement | null>(null);
  const wantQuota = useRef(false);
  const pendingRow = useRef<number | null>(null);
  const height = useRef(rowHeight());
  const all = api.accounts;
  const sorted = all === null ? [] : sortAccounts(all);
  const list = filterAccounts(sorted, query);
  const virtual = list.length > VIRTUAL_FROM;
  const range = virtual
    ? windowRange(scrollTop, VIEWPORT, height.current, list.length, OVERSCAN)
    : { first: 0, last: list.length };
  const rows = list.slice(range.first, range.last);

  // An account that left (deleted here or elsewhere) closes its details.
  useEffect(() => {
    if (all !== null) {
      setOpen((now) => detailsAfterList(now, all));
    }
  }, [all]);

  // Opening the details puts the focus in Quota; an arrow key that scrolled a row into the
  // window puts it on that row's name.
  useLayoutEffect(() => {
    if (wantQuota.current && quota.current !== null) {
      quota.current.focus();
      wantQuota.current = false;
    }
    if (pendingRow.current !== null) {
      const id = list[pendingRow.current]?.id;
      const target = id === undefined ? null : frame.current?.querySelector<HTMLElement>(`[data-account-name="${id}"]`);
      if (target) {
        target.focus();
        pendingRow.current = null;
      }
    }
  });

  const focusName = useCallback((id: string) => {
    window.setTimeout(() => frame.current?.querySelector<HTMLElement>(`[data-account-name="${id}"]`)?.focus(), 0);
  }, []);

  const toggle = (id: string) => {
    wantQuota.current = open !== id;
    setOpen((now) => toggleDetails(now, id));
  };

  const onDeleted = (id: string) => {
    api.setAccounts((now) => now?.filter((a) => a.id !== id) ?? now);
    setOpen(null);
    api.refresh();
    if (focusAfter("deleted") === "filter") {
      window.setTimeout(() => filter.current?.focus(), 0);
    }
  };

  const move = (index: number, key: string) => {
    const step = rowStep(index, key, list.length, PAGE, range, {
      virtual,
      top: frame.current?.scrollTop ?? 0,
      viewport: VIEWPORT,
      rowHeight: height.current,
    });
    if (step === null) {
      return false;
    }
    const id = list[step.to]?.id;
    const target = id === undefined ? null : frame.current?.querySelector<HTMLElement>(`[data-account-name="${id}"]`);
    if (target) {
      // Drawn: focus it now. The layout effect below runs only after a state change, and an arrow
      // key inside the window changes none (M2 of the b2b UX review).
      target.focus();
    } else {
      pendingRow.current = step.to;
    }
    if (step.scrollTop !== null && frame.current) {
      frame.current.scrollTop = step.scrollTop;
      setScrollTop(frame.current.scrollTop);
    }
    return true;
  };

  const before = virtual ? range.first * height.current : 0;
  const after = virtual ? (list.length - range.last) * height.current : 0;
  return (
    <section aria-labelledby="admin-accounts" className={SECTION}>
      <Tooltip side="bottom" content={all === null ? "" : cloud_admin_accounts_tooltip(all.length)}>
        <h2 id="admin-accounts" tabIndex={-1} className={`${HEADING} w-fit`}>
          {text.accounts}
        </h2>
      </Tooltip>
      <SearchField
        aria-label={text.findAccount}
        placeholder={text.findAccount}
        className="w-full max-w-[320px]"
        inputRef={filter}
        value={query}
        onValue={(next) => {
          setQuery(next);
          setScrollTop(0);
          if (frame.current) {
            frame.current.scrollTop = 0;
          }
        }}
      />
      <div
        ref={frame}
        className={`${FRAME} ${virtual ? "overflow-y-auto" : ""}`}
        style={virtual ? { maxHeight: VIEWPORT } : undefined}
        onScroll={(event) => virtual && setScrollTop(event.currentTarget.scrollTop)}
      >
        <table className={TABLE} aria-rowcount={list.length + 1}>
          <thead>
            <tr>
              <th scope="col" className={TH}>
                {text.name}
              </th>
              <th scope="col" className={TH}>
                {text.provider}
              </th>
              <th scope="col" className={TH}>
                {text.created}
              </th>
              <th scope="col" className={TH}>
                {text.lastSignIn}
              </th>
              <th scope="col" className={`${TH} ${NUM}`}>
                {text.rooms}
              </th>
              <th scope="col" className={`${TH} ${NUM}`}>
                {text.stored}
              </th>
              <th scope="col" className={`${TH} ${NUM}`}>
                {text.quota}
              </th>
              <th scope="col" className={TH}>
                {text.state}
              </th>
            </tr>
          </thead>
          <tbody>
            {before > 0 ? (
              <tr aria-hidden style={{ height: before }}>
                <td colSpan={8} />
              </tr>
            ) : null}
            {rows.map((account, offset) => {
              const index = range.first + offset;
              const isOpen = open === account.id;
              const shown = account_shown_name(account.name);
              return (
                <Fragment key={account.id}>
                  <tr aria-rowindex={index + 2}>
                    <td className={`${TD} max-w-[200px]`}>
                      <Tooltip side="bottom" content={shown}>
                      <button
                        type="button"
                        data-account-name={account.id}
                        aria-expanded={isOpen}
                        aria-controls={`admin-details-${account.id}`}
                        aria-label={cloud_admin_details_name(shown)}
                        className="flex max-w-full items-center gap-1 rounded-[2px] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                        onClick={() => toggle(account.id)}
                        onKeyDown={(event) => {
                          if (event.key === "Escape" && isOpen) {
                            event.preventDefault();
                            setOpen(null);
                            return;
                          }
                          if (move(index, event.key)) {
                            event.preventDefault();
                          }
                        }}
                      >
                        {isOpen ? <ChevronDown size={14} aria-hidden className="shrink-0" /> : <ChevronRight size={14} aria-hidden className="shrink-0" />}
                        <span dir="auto" className="min-w-0 truncate">
                          {shown}
                        </span>
                      </button>
                      </Tooltip>
                    </td>
                    <td className={TD}>{account.provider}</td>
                    <td className={TD}>{cloud_admin_iso_day(account.created)}</td>
                    <td className={TD}>{cloud_admin_iso_day(account.lastSignIn)}</td>
                    <td className={`${TD} ${NUM}`}>{account.rooms}</td>
                    <td className={`${TD} ${NUM}`}>{cloud_admin_bytes_text(account.bytes)}</td>
                    <td className={`${TD} ${NUM}`}>{cloud_admin_quota_text(account.quota ?? -1)}</td>
                    <td className={TD}>
                      <StateCell account={account} />
                    </td>
                  </tr>
                  {isOpen ? (
                    <tr>
                      <td colSpan={8} id={`admin-details-${account.id}`} className="border-b border-[var(--field-border)] p-2">
                        <AccountDetails
                          account={account}
                          api={api}
                          quotaRef={(element) => {
                            quota.current = element;
                          }}
                          onDeleted={onDeleted}
                          onClose={() => {
                            setOpen(null);
                            if (focusAfter("closed") === "name") {
                              focusName(account.id);
                            }
                          }}
                        />
                      </td>
                    </tr>
                  ) : null}
                </Fragment>
              );
            })}
            {after > 0 ? (
              <tr aria-hidden style={{ height: after }}>
                <td colSpan={8} />
              </tr>
            ) : null}
          </tbody>
        </table>
      </div>
    </section>
  );
}
