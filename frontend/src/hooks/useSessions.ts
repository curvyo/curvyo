// The account's sessions in the Account block, browser and desktop alike
// (`specs/yccg-cloud/ux-notes.md` 16.5): opening the disclosure reads the list, the window focus
// reads it again while it is open, and Sign out on a row ends that one sign-in. The rules are
// `lib/accountApp.ts`; the request is the port's (the page's own origin in a browser, the host on
// the desktop); every word is Rust's.

import { useCallback, useEffect, useRef, useState } from "react";

import {
  type SessionRow,
  SESSIONS_SHOWN,
  focusAfterRevoke,
  orderSessions,
  readRevoke,
  readSessions,
} from "@/lib/accountApp";

/** How the list and a revoke reach the cloud: the answer's status (0: none) and text. */
export interface SessionsPort {
  list: () => Promise<{ status: number; text: string }>;
  revoke: (id: string) => Promise<{ status: number; text: string }>;
}

/** What a list or revoke that did not work says under the list. */
export type SessionsAlert = "offline" | "failed" | null;

export interface SessionsApi {
  open: boolean;
  toggle: () => void;
  /** The rows in their order; `null` until the cloud answered. */
  rows: SessionRow[] | null;
  loading: boolean;
  alert: SessionsAlert;
  /** Unix seconds when the list was read, for "today" and "yesterday". */
  now: number;
  /** More than the first ten rows show. */
  all: boolean;
  showAll: () => void;
  /** The id whose Sign out is being asked. */
  busy: string | null;
  revoke: (id: string) => void;
  /** Where the focus goes after a revoke: a row id, or `""` for the disclosure row; `undefined`
   * when nobody wants it. */
  focus: string | undefined;
  settleFocus: () => void;
}

/** The sessions of the signed-in account. `ended` runs when the cloud says this sign-in is over
 * (a 401, or the revoke of this very device's session). */
export function useSessions(port: SessionsPort, ended: () => void): SessionsApi {
  const [open, setOpen] = useState(false);
  const [rows, setRows] = useState<SessionRow[] | null>(null);
  const [alert, setAlert] = useState<SessionsAlert>(null);
  const [all, setAll] = useState(false);
  const [now, setNow] = useState(0);
  const [busy, setBusy] = useState<string | null>(null);
  const [focus, setFocus] = useState<string | undefined>(undefined);
  const generation = useRef(0);
  const rowsRef = useRef<SessionRow[] | null>(null);
  const allRef = useRef(false);

  const read = useCallback(async () => {
    generation.current += 1;
    const mine = generation.current;
    const answer = await port.list();
    if (mine !== generation.current) {
      return;
    }
    if (answer.status === 401) {
      ended();
      return;
    }
    const list = readSessions(answer.status, answer.text);
    if (list === null) {
      setAlert(answer.status === 0 || answer.status === 502 || answer.status === 504 ? "offline" : "failed");
      return;
    }
    setNow(Math.floor(Date.now() / 1000));
    const ordered = orderSessions(list);
    rowsRef.current = ordered;
    setRows(ordered);
    setAlert(null);
  }, [port, ended]);

  useEffect(() => {
    if (!open) {
      return undefined;
    }
    // Opening reads the list (the toggle); the window focus reads it again while it is open.
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [open, read]);

  const revoke = useCallback(
    async (id: string) => {
      setBusy(id);
      setAlert(null);
      const answer = await port.revoke(id);
      setBusy(null);
      const result = readRevoke(answer.status, answer.text);
      if (result.kind === "signed-out" || (result.kind === "done" && result.current)) {
        ended();
        return;
      }
      if (result.kind !== "done") {
        setAlert(result.kind);
        return;
      }
      const before = rowsRef.current ?? [];
      const index = before.findIndex((row) => row.id === id);
      const left = before.filter((row) => row.id !== id);
      rowsRef.current = left;
      setRows(left);
      setFocus(focusAfterRevoke(before.map((row) => row.id), index, allRef.current ? undefined : SESSIONS_SHOWN) ?? "");
    },
    [port, ended],
  );

  return {
    open,
    toggle: () => {
      if (!open) {
        void read();
      }
      setOpen(!open);
    },
    now,
    rows,
    loading: open && rows === null && alert === null,
    alert,
    all,
    showAll: () => {
      allRef.current = true;
      setAll(true);
      // The focus goes to the 11th row's button (the first one that was folded).
      setFocus(rowsRef.current?.[SESSIONS_SHOWN]?.id);
    },
    busy,
    revoke: (id) => void revoke(id),
    focus,
    settleFocus: () => setFocus(undefined),
  };
}
