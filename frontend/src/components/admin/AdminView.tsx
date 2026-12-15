// The cloud admin view at `/#admin` (`specs/yccg-cloud/ux-notes.md` 15.7 to 15.10, 15.13): the
// page of an admin whose window is open, or the fresh sign-in of one whose window ended. It holds
// no editor, no wasm session and no sync connection (CLOUD-ADMIN-TAB). Every text is Rust's.

import { CircleUserRound } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { AccountsSection } from "@/components/admin/AccountsSection";
import { LoginSettings } from "@/components/admin/LoginSettings";
import { ProvidersAdmins } from "@/components/admin/ProvidersAdmins";
import { SignInRequests } from "@/components/admin/SignInRequests";
import { MUTED } from "@/components/admin/adminUi";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { TEXT_LINK_CLASS } from "@/components/ui/looks";
import { useCloudAdmin } from "@/hooks/useCloudAdmin";
import { type Alert, START_PATH, readStart, startBody } from "@/lib/account";
import { alertText } from "@/lib/accountText";
import { type AdminPage, announcementOf } from "@/lib/cloudAdminView";
import { adminTexts } from "@/lib/cloudAdminText";
import { writeIntent } from "@/lib/cloudAdminView";
import { getText, jsonPost } from "@/lib/fetchText";
import {
  account_opening_text,
  account_shown_name,
  account_sign_in_with,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** What the entry learned about the signed-in admin. */
export interface AdminWho {
  name: string;
  /** The provider of the session: the one fresh sign-in the page can offer. */
  providerId: string;
  provider: string;
}

/** The admin window older than 12 hours (or ended while open): only the header and the sign-in. */
function FreshSignIn({ who, ended, alert }: { who: AdminWho; ended: boolean; alert: Alert | null }) {
  const text = adminTexts();
  const [busy, setBusy] = useState(false);
  const [status, setStatus] = useState("");
  const [failed, setFailed] = useState<Alert | null>(alert);
  const providers = [{ id: who.providerId, name: who.provider }];
  const press = async () => {
    setBusy(true);
    setFailed(null);
    setStatus(account_opening_text(who.provider));
    // The page comes back to `#admin` after the sign-in's return (ux-notes 15.7).
    writeIntent(() => window.sessionStorage, true);
    const answer = await getText(START_PATH, jsonPost(startBody(who.providerId)), 20_000);
    const read = readStart(who.providerId, answer.status, answer.text);
    if (read.kind === "go") {
      window.location.assign(read.location);
      return;
    }
    writeIntent(() => window.sessionStorage, false);
    setBusy(false);
    setStatus("");
    setFailed(read.alert);
  };
  return (
    <div className="flex max-w-[360px] flex-col gap-2">
      <p className="text-sm text-[var(--toolbar-icon)]">{ended ? text.rightsEnded : text.freshSignIn}</p>
      <Button icon={CircleUserRound} busy={busy} aria-disabled={busy || undefined} onClick={() => !busy && void press()}>
        {account_sign_in_with(who.provider)}
      </Button>
      <p role="status" aria-live="polite" className="sr-only">
        {status}
      </p>
      {failed ? <AlertLine>{alertText(failed, providers)}</AlertLine> : null}
    </div>
  );
}

export default function AdminView({
  who,
  initial,
  cloudName,
  alert,
}: {
  who: AdminWho;
  initial: AdminPage;
  cloudName: string;
  /** The outcome of a sign-in that did not make the window fresh (its return was read once). */
  alert: Alert | null;
}) {
  const text = adminTexts();
  const api = useCloudAdmin(initial);
  const heading = useRef<HTMLHeadingElement>(null);
  const [focused, setFocused] = useState(false);
  useEffect(() => {
    document.title = text.title;
  }, [text.title]);
  // On load the focus is on the h1 (ux-notes 15.13), once.
  useEffect(() => {
    if (!focused) {
      heading.current?.focus();
      setFocused(true);
    }
  }, [focused]);
  // The page changed to the fresh sign-in under the person's hands: the focus goes to the h1.
  const phase = api.page.phase;
  const was = useRef(phase);
  useEffect(() => {
    if (was.current !== phase) {
      heading.current?.focus();
    }
    was.current = phase;
  }, [phase]);
  // The admin rights that ended are said once, in the page's one live region (S1): the sentence
  // that appears with the fresh sign-in is not a change a screen reader would announce.
  const page = api.page;
  const lastPage = useRef(page);
  const { say } = api;
  useEffect(() => {
    if (announcementOf(lastPage.current, page) === "rightsEnded") {
      say(text.rightsEnded);
    }
    lastPage.current = page;
  }, [page, say, text.rightsEnded]);
  return (
    <main aria-label={text.title} className="h-dvh overflow-y-auto bg-[var(--panel-bg)] text-[var(--toolbar-icon)]">
      <div className="mx-auto flex max-w-[1040px] flex-col gap-6 px-4 py-4">
        <header className="flex flex-wrap items-baseline gap-x-3 gap-y-1">
          <h1 ref={heading} tabIndex={-1} className="text-base font-semibold outline-none">
            {text.title}
          </h1>
          {cloudName === "" ? null : <span className={MUTED}>{cloudName}</span>}
          <span className="ml-auto flex items-baseline gap-3 text-xs">
            <span dir="auto">{account_shown_name(who.name)}</span>
            <a href="/" className={TEXT_LINK_CLASS}>
              {text.back}
            </a>
          </span>
        </header>
        {api.page.phase === "fresh" ? (
          <FreshSignIn who={who} ended={api.page.ended} alert={alert} />
        ) : (
          <>
            <AccountsSection api={api} />
            <SignInRequests api={api} />
            <LoginSettings api={api} />
            <ProvidersAdmins overview={api.overview} />
          </>
        )}
        <p role="status" aria-live="polite" className="sr-only">
          {api.status}
        </p>
      </div>
    </main>
  );
}
