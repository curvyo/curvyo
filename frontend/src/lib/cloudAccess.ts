// What a cloud that requires a login makes a device do (`specs/yccg-cloud/ux-notes.md` 15.3 to
// 15.5): when a refused device asks again, which state a view names, when a grace line becomes an
// alert and which announcements were made. No words are here: every text is
// `curvyo-ui-core::cloud_access_text`'s. Pure, so `tests/cloudAccess.test.ts` covers it.

/** What the cloud refused, as the wasm views name it (`Access::name`). */
export type AccessKind = "login-required" | "account-disabled" | "needs-newer";

/** A refused device asks again after this long (ux-notes 15.3, CLOUD-RETRY): at start, on window
 * focus and every 10 minutes, so an Enable or a link made elsewhere is found without a press. */
export const ACCESS_RETRY_MS = 600_000;

/** The grace line becomes an alert this long before its end (CLOUD-GRACE-ALERT). */
export const GRACE_ALERT_MS = 7 * 24 * 3_600_000;

/** The access state a view names, `null` for none or a word this build does not know. */
export function readAccessKind(word: string | undefined | null): AccessKind | null {
  return word === "login-required" || word === "account-disabled" || word === "needs-newer" ? word : null;
}

/** What `access` in a view JSON holds. */
export interface AccessView {
  kind: AccessKind;
  word: string;
  state: string;
  line: string;
  signInAgain: boolean;
}

/** The `access` of a share or devices view; `null` when nothing was refused. */
export function readAccess(value: unknown): AccessView | null {
  if (value === null || typeof value !== "object") {
    return null;
  }
  const fields = value as Record<string, unknown>;
  const kind = readAccessKind(typeof fields.kind === "string" ? fields.kind : null);
  if (kind === null || typeof fields.word !== "string" || typeof fields.line !== "string") {
    return null;
  }
  return {
    kind,
    word: fields.word,
    state: typeof fields.state === "string" ? fields.state : fields.word,
    line: fields.line,
    signInAgain: fields.signInAgain === true,
  };
}

/** The `grace` of a devices view: the first second the cloud refuses the device, and the
 * desktop's own line (empty in a browser, whose line is the Account block's). */
export interface GraceView {
  end: number;
  line: string;
}

export function readGrace(value: unknown): GraceView | null {
  if (value === null || typeof value !== "object") {
    return null;
  }
  const fields = value as Record<string, unknown>;
  if (typeof fields.end !== "number" || !(fields.end > 0)) {
    return null;
  }
  return { end: fields.end, line: typeof fields.line === "string" ? fields.line : "" };
}

/** Whether the grace line is an alert now: from 7 days before its end. */
export function graceIsAlert(endSeconds: number, nowMs: number): boolean {
  return endSeconds * 1000 - nowMs <= GRACE_ALERT_MS;
}

/** When a refused device asks again: `since` is when it was last refused or asked, `focused`
 * that the window just got the focus. A device that was never refused (`since` `null`) does not
 * ask; one refused asks on focus and when `ACCESS_RETRY_MS` passed. */
export function accessAskDue(since: number | null, now: number, focused: boolean): boolean {
  if (since === null) {
    return false;
  }
  return focused || now - since >= ACCESS_RETRY_MS;
}

/** The ids whose announcement was made in this page, so an alert that mounts again (a tab
 * switch) does not announce again (ux-notes 15.13). */
const announced = new Set<string>();

/** Whether `id` was announced already. */
export function wasAnnounced(id: string): boolean {
  return announced.has(id);
}

/** Notes that `id` was announced (the alert that carried it is on screen). */
export function rememberAnnounced(id: string): void {
  announced.add(id);
}

/** Forgets every announcement (a test, or a cloud that was left). */
export function forgetAnnouncements(): void {
  announced.clear();
}

/** The group's refusal on a page on another site than the cloud's (the Pages demo, criterion 59 d,
 * ux-notes 21.6): it cannot sign in, so a login refusal reads `otherSiteLine` ("Link your devices
 * to your account at cloud.lan."), never "Sign in". Other refusals are unchanged. */
export function onOtherSite(access: AccessView | null | undefined, otherSite: boolean, otherSiteLine: string): AccessView | null {
  if (!access) {
    return null;
  }
  return otherSite && access.kind === "login-required" ? { ...access, line: otherSiteLine, signInAgain: false } : access;
}
