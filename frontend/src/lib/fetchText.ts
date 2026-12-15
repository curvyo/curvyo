// The page's one way to ask the cloud's own origin: a request that answers its status and text,
// or status 0 for no answer (a timeout, a refused connection). Used by the Account block and the
// cloud admin view; what an answer means is `lib/account.ts` and `lib/cloudAdmin.ts`.

/** One request with a timeout; the cache is never used. */
export async function getText(path: string, init: RequestInit, timeoutMs: number): Promise<{ status: number; text: string }> {
  const controller = new AbortController();
  const timer = window.setTimeout(() => controller.abort(), timeoutMs);
  try {
    const response = await fetch(path, { ...init, signal: controller.signal, cache: "no-store" });
    return { status: response.status, text: await response.text() };
  } catch {
    return { status: 0, text: "" };
  } finally {
    window.clearTimeout(timer);
  }
}

/** A JSON `POST` of the cloud's own origin: the CSRF rule wants `application/json` (ADR k68q
 * decision 7) and the cookie. */
export function jsonPost(body: string): RequestInit {
  return {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body,
    credentials: "same-origin",
  };
}
