// The two ways the sessions list reaches the cloud (`specs/yccg-cloud/ux-notes.md` 16.5): a
// browser asks its own origin with its cookie, the desktop asks the host, which holds the bearer
// and answers only the cloud's status and body.

import { type HostRaw, revokeBody } from "@/lib/accountApp";
import { ME_TIMEOUT_MS } from "@/lib/account";
import { getText, jsonPost } from "@/lib/fetchText";
import { invoke } from "@/platform/host";
import type { SessionsPort } from "@/hooks/useSessions";

const SESSIONS_PATH = "/api/sessions";
const REVOKE_PATH = "/api/sessions/revoke";

/** The page's own origin. */
export const browserSessions: SessionsPort = {
  list: () => getText(SESSIONS_PATH, { credentials: "same-origin" }, ME_TIMEOUT_MS),
  revoke: (id) => getText(REVOKE_PATH, jsonPost(revokeBody(id)), ME_TIMEOUT_MS * 2),
};

async function asked(call: () => Promise<HostRaw>): Promise<{ status: number; text: string }> {
  try {
    const raw = await call();
    return { status: raw.status, text: raw.body };
  } catch {
    return { status: 0, text: "" };
  }
}

/** The desktop's cloud at the Server row's `address`. */
export function desktopSessions(address: string): SessionsPort {
  return {
    list: () => asked(() => invoke<HostRaw>("cloud_sessions", { address })),
    revoke: (id) => asked(() => invoke<HostRaw>("cloud_revoke", { address, id })),
  };
}
