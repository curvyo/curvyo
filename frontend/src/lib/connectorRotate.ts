// Rotate credentials from the Connectors section (`specs/yccg-cloud` ux-notes 22.9, criterion
// 80): through the cloud the owner's app sends `Rotate` inside the end-to-end channel and reads
// `Rotated`; on the local network the host's `connector_rotate` does it and keeps the new pairing.
// Both answer in one shape. No React and no `@/` import, so the tests load it without a bundler.
import type { CloudChannel, CloudState, ConnectorMessage } from "./connectorTransport.ts";

/** How a Rotate credentials ended (the host's `RotateAnswer` in the same shape). */
export type RotateAnswer =
  | { kind: "rotated"; fingerprint: string; unpaired: string[] }
  | { kind: "refused"; cause: string }
  | { kind: "failed"; error: { kind: string; message?: string } };

/** The spec's bound on a rotation (ux-notes 22.9). */
export const ROTATE_MS = 60_000;

/** The link states in which Rotate credentials is greyed: it needs a channel (ux-notes 22.9). */
export function rotateCauseKey(state: CloudState): string | null {
  switch (state) {
    case "lost":
      return "connection-lost";
    case "offline":
      return "offline-word";
    case "notVerified":
      return "not-verified-word";
    case "ready":
      return null;
    default:
      return "connecting-cause";
  }
}

/** `0064`'s fingerprint form of a 64-hex SPKI hash: its first 16 bytes, upper case, in groups of 4. */
export function spkiFingerprint(spkiSha256: string): string {
  const hex = spkiSha256.replace(/[^0-9a-fA-F]/g, "").slice(0, 32).toUpperCase();
  return (hex.match(/.{1,4}/g) ?? []).join(" ");
}

const REAL_TIMERS = {
  set: (run: () => void, ms: number) => setTimeout(run, ms),
  clear: (handle: unknown) => clearTimeout(handle as ReturnType<typeof setTimeout>),
};

/** Rotates through `channel`: opens it when it is not open, sends `Rotate`, reads the answer. */
export async function rotateThroughCloud(
  channel: CloudChannel,
  timers: { set: (run: () => void, ms: number) => unknown; clear: (handle: unknown) => void } = REAL_TIMERS,
): Promise<RotateAnswer> {
  if (channel.state() !== "ready") {
    const opened = await channel.open();
    if (typeof opened === "string") return { kind: "failed", error: { kind: "state", message: opened } };
  }
  const answer = new Promise<RotateAnswer>((resolve) => {
    let done = false;
    const finish = (value: RotateAnswer) => {
      if (done) return;
      done = true;
      off();
      timers.clear(timer);
      resolve(value);
    };
    const off = channel.subscribe((event) => {
      if ("state" in event) {
        if (event.state !== "ready") finish({ kind: "failed", error: { kind: "state", message: event.state } });
        return;
      }
      const message: ConnectorMessage = event.message;
      if (message.type === "Rotated") {
        const unpaired = Array.isArray(message.unpaired) ? (message.unpaired as { name?: unknown }[]) : [];
        finish({
          kind: "rotated",
          fingerprint: spkiFingerprint(String(message.spki_sha256 ?? "")),
          unpaired: unpaired.map((client) => String(client.name ?? "")).filter((name) => name !== ""),
        });
      }
      if (message.type === "Error") finish({ kind: "refused", cause: String(message.message ?? message.code ?? "").replace(/\.$/, "") });
    });
    const timer = timers.set(() => finish({ kind: "failed", error: { kind: "timedOut" } }), ROTATE_MS);
  });
  channel.send({ type: "Rotate" });
  return answer;
}

/** The line under the button after a rotation: the names that must pair again ("" for none), or
 * the failure's cause for `could-not-rotate`. */
export function rotateOutcome(answer: RotateAnswer, word: (key: string) => string): { unpaired: string[] } | { cause: string } {
  switch (answer.kind) {
    case "rotated":
      return { unpaired: answer.unpaired };
    case "refused":
      return { cause: answer.cause };
    case "failed": {
      const message = answer.error.message;
      if (answer.error.kind === "state" && message === "offline") return { cause: word("machine-offline") };
      if (answer.error.kind === "state" && message === "notVerified") return { cause: word("not-verified-word") };
      if (answer.error.kind === "other" && message) return { cause: message };
      return { cause: word("connection-lost") };
    }
  }
}
