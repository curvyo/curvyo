// A browser's backup records and the account (`specs/yccg-cloud` criterion 33, ADR zway decision
// 5): the passkey record's id and write key are kept sealed in this browser's key store
// (`backup-keys`, 80 bytes: allows link, replace and delete, never reading), the recovery record's
// are in the devices list. A signed-in device links every record it holds a write key for, once
// per account and session, with no passkey prompt and no word on screen. A write carries the
// login ticket of a signed-in browser (closes the debt "a key backup write carries no ticket").

import { browserKeyStore } from "@/lib/deviceKeyStore";
import { wasmReady } from "@/lib/editorSession";
import { type BackupOutcome, runExchange } from "@/lib/keyBackup";
import { linkKey, pendingLinks } from "@/lib/recoveryCode";
import { relayCredentials } from "@/lib/relayCredentialState";
import { WasmKeyBackup, type WasmDeviceGroup, ticket_frame } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The key store record of the passkey record's id and write key. */
export const BACKUP_KEYS_RECORD = "backup-keys";

/** The records linked in this page's session: `id:account`. */
const linked = new Set<string>();

/** Forgets what was linked: "Link to my account" links again. */
export function forgetLinks(): void {
  linked.clear();
}

function hex(bytes: Uint8Array): string {
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Keeps the passkey record's 80 bytes (`key_backup_writer_bytes`) sealed in the key store. */
export async function saveBackupKeys(bytes: Uint8Array): Promise<void> {
  await browserKeyStore.save(BACKUP_KEYS_RECORD, bytes);
}

/** The stored passkey record keys, or `null`. */
export async function loadBackupKeys(): Promise<Uint8Array | null> {
  return browserKeyStore.load(BACKUP_KEYS_RECORD).catch(() => null);
}

/** Forgets the stored passkey record keys (the mark leaves with them). */
export async function removeBackupKeys(): Promise<void> {
  await browserKeyStore.remove(BACKUP_KEYS_RECORD).catch(() => undefined);
}

/** A ticket for a connection to `address`, with the account it stands for; `null` without a session. */
export async function ticketFor(address: string): Promise<{ frame: Uint8Array; account: Uint8Array } | null> {
  await wasmReady();
  const prepared = await relayCredentials.prepare(address);
  if (prepared === "retry" || prepared.ticket.length !== 32 || prepared.account.length !== 16) {
    return null;
  }
  return { frame: ticket_frame(prepared.ticket), account: prepared.account };
}

/** Runs `backup` on its own socket, with a ticket when this browser has a session. */
export async function runTicketed(address: string, backup: WasmKeyBackup): Promise<BackupOutcome> {
  const ticket = await ticketFor(address);
  return runExchange(address, backup, ticket?.frame ?? null);
}

/** Links one record: `make` builds the exchange for the account. Silent: any outcome is dropped. */
async function linkOne(address: string, make: (account: Uint8Array) => WasmKeyBackup | undefined): Promise<void> {
  const ticket = await ticketFor(address);
  if (!ticket) {
    return;
  }
  const backup = make(ticket.account);
  if (backup) {
    await runExchange(address, backup, ticket.frame);
  }
}

/** Links the record `keys` (a passkey record's 80 bytes) now. */
export function linkStored(address: string, keys: Uint8Array): Promise<void> {
  return linkOne(address, (account) => WasmKeyBackup.link_stored(keys, account));
}

/** Links every record this device holds a write key for that was not linked in this session:
 * the stored passkey record and the group's recovery records. No dialog, no line. */
export async function linkHeldRecords(address: string, group: WasmDeviceGroup): Promise<void> {
  const ticket = await ticketFor(address);
  if (!ticket) {
    return;
  }
  const account = hex(ticket.account);
  const held: { id: string; make: () => WasmKeyBackup | undefined }[] = [];
  const keys = await loadBackupKeys();
  if (keys && keys.length === 80) {
    held.push({ id: hex(keys.slice(0, 16)), make: () => WasmKeyBackup.link_stored(keys, ticket.account) });
  }
  for (let index = 0; index < group.recovery_record_count(); index += 1) {
    const at = index;
    held.push({ id: group.recovery_record_id(at), make: () => group.recovery_record_link(at, ticket.account) });
  }
  const todo = new Set(
    pendingLinks(
      held.map((h) => h.id),
      linked,
      account,
    ),
  );
  for (const record of held.filter((h) => todo.has(h.id))) {
    linked.add(linkKey(record.id, account));
    const backup = record.make();
    if (backup) {
      await runExchange(address, backup, ticket.frame).catch(() => undefined);
    }
    // A ticket serves one connection: the next record asks for its own.
    const next = await ticketFor(address);
    if (!next) {
      return;
    }
    ticket.frame = next.frame;
  }
}
