// The Sign-in requests section (`specs/yccg-cloud/ux-notes.md` 15.9, criterion 24): the refused
// sign-ins of the last 24 hours with Allow, which creates an account for a person refused for
// want of one. No subject is shown; the reference is what the person read to the admin.

import { UserPlus } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { FRAME, HEADING, MONO, SECTION, TABLE, TD, TH } from "@/components/admin/adminUi";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import type { AdminApi } from "@/hooks/useCloudAdmin";
import { ALLOW_PATH, type Refused, allowBody, readOk } from "@/lib/cloudAdmin";
import { adminTexts, refusalText } from "@/lib/cloudAdminText";
import { allowState, allowedAfter, refusalKey } from "@/lib/cloudAdminView";
import {
  account_shown_name,
  cloud_admin_allow_name,
  cloud_admin_reason,
  cloud_admin_request_time,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export function SignInRequests({ api }: { api: AdminApi }) {
  const text = adminTexts();
  const [allowed, setAllowed] = useState<ReadonlySet<string>>(new Set());
  const [busy, setBusy] = useState<string | null>(null);
  const [line, setLine] = useState("");
  /** The cell that reads "Allowed" takes the focus the pressed button had (ux-notes 15.9). */
  const allowedCell = useRef<HTMLSpanElement | null>(null);
  const focusAllowed = useRef(false);
  const rows = api.refused;
  useEffect(() => {
    if (focusAllowed.current && allowedCell.current !== null) {
      allowedCell.current.focus();
      focusAllowed.current = false;
    }
  });
  const providerName = (id: string) => api.overview?.providers.find((p) => p.id === id)?.name ?? id;

  const allow = async (row: Refused) => {
    setBusy(row.ref);
    setLine("");
    const result = await api.call(ALLOW_PATH, readOk, allowBody(row.ref));
    setBusy(null);
    if (result.kind === "ok") {
      focusAllowed.current = true;
      setAllowed((now) => allowedAfter(now, row.ref));
      api.say(text.allowed);
      // Only the accounts: the row stays, reading "Allowed", until the lists are read again at
      // the window's next focus (M3 of the b2b UX review).
      api.refreshAccounts();
      return;
    }
    const key = refusalKey(result);
    setLine(key === null ? "" : refusalText(key));
    // A list that moved on (someone else allowed it, or it aged out) is read again.
    api.refresh();
  };

  return (
    <section aria-labelledby="admin-requests" className={SECTION}>
      <h2 id="admin-requests" tabIndex={-1} className={HEADING}>
        {text.requests}
      </h2>
      {rows === null ? null : rows.length === 0 ? (
        <p className="text-xs text-[var(--panel-muted-fg)]">{text.noRefused}</p>
      ) : (
        <div className={FRAME}>
          <table className={TABLE}>
            <thead>
              <tr>
                <th scope="col" className={TH}>
                  {text.time}
                </th>
                <th scope="col" className={TH}>
                  {text.provider}
                </th>
                <th scope="col" className={TH}>
                  {text.reference}
                </th>
                <th scope="col" className={TH}>
                  {text.name}
                </th>
                <th scope="col" className={TH}>
                  {text.reason}
                </th>
                <th scope="col" className={TH}>
                  <span className="sr-only">{text.allow}</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const state = allowState(row.reason);
                const shown = account_shown_name(row.name);
                const reason = state === "limit" ? text.accountLimit : text.filterReason;
                return (
                  <tr key={`${row.ref}:${row.time}`}>
                    <td className={TD}>{cloud_admin_request_time(row.time)}</td>
                    <td className={TD}>{providerName(row.provider)}</td>
                    <td className={`${TD} ${MONO} font-semibold`}>{row.ref}</td>
                    <td className={`${TD} max-w-[200px] truncate`} dir="auto">
                      <Tooltip side="bottom" content={shown}>
                        <span>{shown}</span>
                      </Tooltip>
                    </td>
                    <td className={TD}>{cloud_admin_reason(row.reason)}</td>
                    <td className={TD}>
                      {allowed.has(row.ref) ? (
                        <span
                          tabIndex={-1}
                          ref={(element) => {
                            allowedCell.current = element;
                          }}
                          className="outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                        >
                          {text.allowed}
                        </span>
                      ) : state === "absent" ? null : state === "button" ? (
                        <Button
                          icon={UserPlus}
                          busy={busy === row.ref}
                          aria-label={cloud_admin_allow_name(shown, row.ref)}
                          aria-disabled={busy !== null || undefined}
                          onClick={() => {
                            if (busy === null) {
                              void allow(row);
                            }
                          }}
                        >
                          {text.allow}
                        </Button>
                      ) : (
                        <Tooltip side="left" content={reason}>
                          <Button
                            icon={UserPlus}
                            aria-label={cloud_admin_allow_name(shown, row.ref)}
                            aria-disabled
                            aria-description={reason}
                          >
                            {text.allow}
                          </Button>
                        </Tooltip>
                      )}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {line !== "" ? <AlertLine>{line}</AlertLine> : null}
    </section>
  );
}
