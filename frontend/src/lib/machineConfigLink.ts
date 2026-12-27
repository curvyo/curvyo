// Wires the connector's machine config to the session's config link (`specs/bkdk` slice 1b step 4):
// what the watcher heard goes to the session once per change, what the session wants stored goes
// to the host. The rules live in the session (`curvyo-editor-wasm` `config_link`).
import type { LinkEntry } from "@/lib/connectorLink";

/** The session calls this wiring makes. */
export interface ConfigSession {
  machine_config_take(id: string, answer: string, owner: boolean, connector: string, nowMs: number): boolean;
  machine_config_lost(id: string, nowMs: number): void;
  machine_config_formats(id: string, answer: string): void;
  machine_config_outgoing_json(): string;
  machine_config_answer(id: string, answer: string, nowMs: number): void;
}

/** What was last given to the session per machine, so a change is given once. */
export type Given = Map<string, unknown>;

/** Gives the session every machine's changed config word; `true` when a copy changed. */
export function takeConfigs(
  session: ConfigSession,
  ids: readonly string[],
  entryOf: (id: string) => LinkEntry,
  given: Given,
  nowMs: number,
): boolean {
  let changed = false;
  for (const id of ids) {
    const entry = entryOf(id);
    session.machine_config_formats(id, JSON.stringify(entry.configFormats ?? []));
    const word = entry.machineConfig;
    if (given.get(id) === word) continue;
    given.set(id, word);
    if (word === null || word === undefined) {
      session.machine_config_lost(id, nowMs);
      changed = true;
      continue;
    }
    // The role is not known before the first status of the connection: a member's silent take
    // would overwrite an offline-edited copy without the block (S1b-C19), so wait for it.
    const role = entry.session?.role;
    if (role === undefined) {
      given.delete(id);
      continue;
    }
    const answer = word === "unsupported" ? "unsupported" : JSON.stringify(word);
    const owner = role === "Owner";
    changed = session.machine_config_take(id, answer, owner, entry.paired?.connectorName ?? "", nowMs) || changed;
  }
  return changed;
}

interface Outgoing {
  profileId: string;
  config: unknown;
  base: string | null;
}

/** Sends the edit that waits, once, and gives the connector's answer to the session. */
export async function flushConfigWrite(
  session: ConfigSession,
  addressOf: (id: string) => string,
  invoke: <T>(command: string, args: Record<string, unknown>) => Promise<T>,
  sync: () => void,
): Promise<void> {
  const text = session.machine_config_outgoing_json();
  if (text === "") return;
  const out = JSON.parse(text) as Outgoing;
  let answer: unknown;
  try {
    answer = await invoke("connector_machine_config_command", {
      profileId: out.profileId,
      address: addressOf(out.profileId),
      config: out.config,
      base: out.base,
    });
  } catch {
    answer = { kind: "failed", error: { kind: "other", message: "Connection lost" } };
  }
  session.machine_config_answer(out.profileId, JSON.stringify(answer), Date.now());
  sync();
  // An edit that waited behind this write goes out once the push of the stored one arrived
  // (`takeConfigs`), or at once after a stored answer whose push was first.
  void flushConfigWrite(session, addressOf, invoke, sync);
}

/** The config link of one machine as the session shows it (`machine_config_view_json`). */
export interface ConfigView {
  standing: "offer" | "moved";
  connector: string;
  owner: boolean;
  setup: { value: string; move?: { greyed: string | null } };
  block?: { sentence: string; rows: { name: string; this: string; connector: string; spoken: string }[]; more: number };
  locked?: "block" | "newer" | "member";
  state_line?: string;
  /** The word of the Program group's count: the connector's name for a moved machine. */
  heading: string;
  write?: ConfigWrite;
}

/** The last write of a machine's config (`machine_config_write_json`): it outlives the link. */
export interface ConfigWrite {
  key: string;
  state: "writing" | "invalid" | "changed" | "lost";
  text?: string;
  /** When the write reached this state (ms since the epoch); the 3 s alerts count from it. */
  at_ms: number;
}

/** The sentence under a field or the Setup row for a failed write; `null` while it is on its way. */
export function writeSentence(write: ConfigWrite): string | null {
  switch (write.state) {
    case "writing":
      return null;
    case "invalid":
      return write.text || "Refused";
    case "changed":
      return "Changed by another owner";
    default:
      return "Connection lost";
  }
}

/** How long the alert of a field's write stands (`ux-unify` 4.4, `specs/bkdk` ux-notes 2.4). */
export const WRITE_ALERT_MS = 3000;

/** The alert under a field for `write` `ageMs` after it first stood in its state: "Changed by
 * another owner" and "Not saved: Connection lost" end after [`WRITE_ALERT_MS`]; a refusal of the
 * connector (the field's refusal look) stays until the next commit. `null` while the write is on
 * its way. */
export function writeAlert(write: ConfigWrite, ageMs: number): string | null {
  const sentence = writeSentence(write);
  if (sentence === null) return null;
  if (write.state === "invalid") return sentence;
  if (ageMs >= WRITE_ALERT_MS) return null;
  return write.state === "lost" ? `Not saved: ${sentence}` : sentence;
}

/** Whether a field keeps the text the owner typed: while its write is on its way, after the
 * connector refused it and after another owner was first (one `base` covers the whole config, so
 * the typing is not wiped). A lost connection returns the field to the copy's value. */
export function writeKeepsDraft(write: ConfigWrite | null): boolean {
  return write !== null && write.state !== "lost";
}

/** The step line under the Set up steps' actions for a failed write of the description
 * (`specs/bkdk` ux-notes 2.4); `null` while it is on its way. */
export function stepFailure(write: ConfigWrite): string | null {
  switch (write.state) {
    case "writing":
      return null;
    case "changed":
      return "Changed by another owner. Nothing was stored.";
    case "lost":
      return "Not saved: Connection lost";
    default:
      return write.text || "Refused";
  }
}

/** Move: the session's plan goes to the connector; `null` on success, else the cause for
 * "Not moved: <cause>". */
export async function moveConfig(
  session: ConfigSession & { machine_config_move(id: string): string },
  id: string,
  addressOf: (id: string) => string,
  invoke: <T>(command: string, args: Record<string, unknown>) => Promise<T>,
  sync: () => void,
): Promise<string | null> {
  const planned = JSON.parse(session.machine_config_move(id)) as { plan?: { config: unknown; base: string | null }; error?: string };
  if (!planned.plan) return planned.error || "Connection lost";
  let answer: { kind: string; message?: string };
  try {
    answer = await invoke("connector_machine_config_command", { profileId: id, address: addressOf(id), config: planned.plan.config, base: planned.plan.base });
  } catch {
    answer = { kind: "failed" };
  }
  session.machine_config_answer(id, JSON.stringify(answer), Date.now());
  sync();
  switch (answer.kind) {
    case "stored":
      return null;
    case "invalid":
      return answer.message ?? "Refused";
    case "changed":
      return "Changed by another owner";
    case "ownerRequired":
      return "this app is a member";
    case "unsupported":
      return "Needs a newer connector";
    default:
      return "Connection lost";
  }
}

/** Where the Set up steps' write of a moved machine stands: not sent, on its way, stored, or
 * refused (the step then stays open with the failure line, ux-notes 2.4). */
export type StoreStage = "idle" | "waiting" | "stored" | "failed";

/** The stage after the connector's answer: `write` is `null` once the write has ended well. */
export function nextStoreStage(stage: StoreStage, write: ConfigWrite | null): StoreStage {
  if (stage !== "waiting") return stage;
  if (write === null) return "stored";
  return write.state === "writing" ? "waiting" : "failed";
}
