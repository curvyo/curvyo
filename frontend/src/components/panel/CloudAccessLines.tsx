// The lines of a cloud that refuses or warns a device (`specs/yccg-cloud/ux-notes.md` 15.3 to
// 15.5, 15.13): one access alert per room kind, the grace line, and Sign in again. An alert
// announces once (assertive) when its state first appears in a page, the grace line once
// (polite); neither announces again when a tab mounts it again. Every sentence is Rust's.

import { CircleUserRound } from "lucide-react";
import { type ReactNode, useEffect, useState } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";
import { accountTexts } from "@/lib/accountText";
import { type AccessView, type GraceView, graceIsAlert, rememberAnnounced, wasAnnounced } from "@/lib/cloudAccess";

/** An `AlertLine` that is announced the first time `id` shows in this page, and silent when it
 * mounts again. */
export function OnceAlert({
  id,
  className = "",
  quiet = false,
  children,
}: {
  id: string;
  className?: string;
  /** Another alert says it at this moment: this one is shown but not announced. */
  quiet?: boolean;
  children: ReactNode;
}) {
  const [announce] = useState(() => !quiet && !wasAnnounced(id));
  useEffect(() => {
    rememberAnnounced(id);
  }, [id]);
  return (
    <AlertLine className={className} announce={announce}>
      {children}
    </AlertLine>
  );
}

/** The access alert of one room kind: nothing when the cloud admits the device or the kind has
 * no line (a workspace room of an old app). `scope` names the room kind for the announcement. */
export function AccessAlert({
  access,
  scope,
  quiet = false,
}: {
  access: AccessView | null | undefined;
  scope: string;
  quiet?: boolean;
}) {
  if (!access || access.line === "") {
    return null;
  }
  return (
    <OnceAlert id={`access:${scope}:${access.kind}:${access.word}`} quiet={quiet}>
      {access.line}
    </OnceAlert>
  );
}

/** "Sign in again" under the access alert of My devices after a session ended (criterion 42). */
export function SignInAgainButton({ onPress }: { onPress: () => void }) {
  return (
    <div className="flex gap-2">
      <Button icon={CircleUserRound} onClick={onPress}>
        {accountTexts().signInAgain}
      </Button>
    </div>
  );
}

/** The grace line: a status (polite once) until 7 days before its end, then an alert. `text` is
 * Rust's sentence; an empty one draws nothing. */
export function GraceLine({ grace, text, now }: { grace: GraceView | null | undefined; text: string; now?: number }) {
  // The clock is read once, when the line mounts; a tab that stays open for days redraws it.
  const [mounted] = useState(() => now ?? Date.now());
  if (!grace || text === "") {
    return null;
  }
  const id = `grace:${grace.end}`;
  if (graceIsAlert(grace.end, mounted)) {
    return <OnceAlert id={`${id}:alert`}>{text}</OnceAlert>;
  }
  return <OnceStatus id={id}>{text}</OnceStatus>;
}

function OnceStatus({ id, children }: { id: string; children: ReactNode }) {
  const [announce] = useState(() => !wasAnnounced(id));
  // The polite region is on the page empty and takes its text after the first paint, so it is
  // announced; the visible line carries no live role.
  const [said, setSaid] = useState(false);
  useEffect(() => {
    rememberAnnounced(id);
    if (!announce) {
      return undefined;
    }
    const timer = window.setTimeout(() => setSaid(true), 0);
    return () => window.clearTimeout(timer);
  }, [id, announce]);
  return (
    <>
      <span role="status" aria-live="polite" className="sr-only">
        {said ? children : ""}
      </span>
      <p className={MUTED}>{children}</p>
    </>
  );
}
