// The cloud admin view's data (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10): the overview, the
// accounts and the refused sign-ins read when the page opens and when the window gets the focus,
// and one `call` that every act goes through, so that a 404 (the admin window ended) turns the
// page into the fresh sign-in wherever it comes from. What an answer means is
// `lib/cloudAdmin.ts` and `lib/cloudAdminView.ts`; every word is Rust's.

import { type Dispatch, type SetStateAction, useCallback, useEffect, useRef, useState } from "react";

import { STATUS_MS } from "@/lib/account";
import {
  ACCOUNTS_PATH,
  type Account,
  type AdminResult,
  IDENTITIES_PATH,
  OVERVIEW_PATH,
  type Overview,
  type Refused,
  readAccounts,
  readCall,
  readIdentities,
  readOverview,
} from "@/lib/cloudAdmin";
import { type AdminPage, VIEW, pageAfterCall } from "@/lib/cloudAdminView";
import { getText, jsonPost } from "@/lib/fetchText";

/** The most the page waits for one admin call. */
const CALL_MS = 15_000;

export interface AdminApi {
  page: AdminPage;
  overview: Overview | null;
  accounts: Account[] | null;
  refused: Refused[] | null;
  /** The hidden announcement ("Disabling...", "Counting rooms..."): one polite region says it. */
  status: string;
  say: (text: string) => void;
  /** One call: a `GET` when `body` is absent, else a JSON `POST`. An `ended` answer turns the page
   * into the fresh sign-in. */
  call: <T>(path: string, read: (body: Record<string, unknown>) => T | null, body?: string) => Promise<AdminResult<T>>;
  /** Reads the three lists again (after an act, and when the window gets the focus). */
  refresh: () => void;
  /** Reads only the accounts again (after Allow: the sign-in requests keep their row until the
   * next window focus, ux-notes 15.9). */
  refreshAccounts: () => void;
  setOverview: (overview: Overview) => void;
  /** The accounts as an act left them, before the list is read again. */
  setAccounts: Dispatch<SetStateAction<Account[] | null>>;
}

export function useCloudAdmin(initial: AdminPage = VIEW): AdminApi {
  const [page, setPage] = useState<AdminPage>(initial);
  const [overview, setOverview] = useState<Overview | null>(null);
  const [accounts, setAccounts] = useState<Account[] | null>(null);
  const [refused, setRefused] = useState<Refused[] | null>(null);
  const [status, setStatus] = useState("");
  const phase = useRef(initial.phase);
  phase.current = page.phase;

  const call = useCallback(
    async <T>(path: string, read: (body: Record<string, unknown>) => T | null, body?: string): Promise<AdminResult<T>> => {
      const init: RequestInit = body === undefined ? { credentials: "same-origin" } : jsonPost(body);
      const answer = await getText(path, init, CALL_MS);
      const result = readCall(answer.status, answer.text, read);
      setPage((now) => pageAfterCall(now, result));
      return result;
    },
    [],
  );

  const refresh = useCallback(() => {
    if (phase.current !== "view") {
      return;
    }
    void call(OVERVIEW_PATH, readOverview).then((r) => r.kind === "ok" && setOverview(r.value));
    void call(ACCOUNTS_PATH, readAccounts).then((r) => r.kind === "ok" && setAccounts(r.value));
    void call(IDENTITIES_PATH, readIdentities).then((r) => r.kind === "ok" && setRefused(r.value));
  }, [call]);

  const refreshAccounts = useCallback(() => {
    if (phase.current === "view") {
      void call(ACCOUNTS_PATH, readAccounts).then((r) => r.kind === "ok" && setAccounts(r.value));
    }
  }, [call]);

  useEffect(() => {
    refresh();
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  }, [refresh]);

  // An announcement that was made is emptied again, so it never lingers beside what is true later.
  useEffect(() => {
    if (status === "") {
      return undefined;
    }
    const timer = window.setTimeout(() => setStatus(""), STATUS_MS);
    return () => window.clearTimeout(timer);
  }, [status]);

  return { page, overview, accounts, refused, status, say: setStatus, call, refresh, refreshAccounts, setOverview, setAccounts };
}
