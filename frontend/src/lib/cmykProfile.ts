// The app's CMYK profile (`specs/0022-color-management` R10, ADR p9z7 decision 5): read once from
// the host, given to every new session, and kept again whenever the maker loads or forgets one.
// The host only moves bytes (a file in the config folder on the desktop, IndexedDB in the browser);
// `curvyo-ui-core` reads and converts inside each session. Machine-local, never in a project.
import type { WasmSession } from "@/lib/editorSession";
import { invoke } from "@/platform/host";
import { max_cmyk_profile_bytes } from "@/wasm-bindings/curvyo_editor_wasm.js";

interface StoredProfile {
  name: string;
  bytes: Uint8Array;
}

let stored: StoredProfile | null = null;
let loading: Promise<void> | null = null;

async function readStored(): Promise<void> {
  const name = await invoke<string | null>("read_cmyk_profile_name");
  if (name !== null) {
    stored = { name, bytes: new Uint8Array(await invoke<ArrayBuffer>("read_cmyk_profile_bytes")) };
  }
}

/** Reads the kept profile once; an unreadable store means none. */
export function profileReady(): Promise<void> {
  loading ??= readStored().catch(() => undefined);
  return loading;
}

/** Gives a new session the kept profile; one that no longer reads is no profile. */
export function applyStoredProfile(session: WasmSession): void {
  if (stored) {
    session.restore_cmyk_profile(stored.bytes, stored.name);
  }
}

/** The sentence of a failed read or write of the file. */
function failure(error: unknown): string {
  return error instanceof Error && error.message !== "" ? `Not read: ${error.message}.` : "Not read.";
}

/** Load CMYK profile…: the file dialog, then the session reads it. `""` when taken or cancelled,
 * else the line to show ("Not a CMYK profile.", "File is too large."). */
export async function loadCmykProfile(session: WasmSession): Promise<string> {
  let picked: StoredProfile;
  try {
    const name = await invoke<string | null>("pick_cmyk_profile_file", { limit: max_cmyk_profile_bytes() });
    if (name === null) {
      return "";
    }
    const bytes = new Uint8Array(await invoke<ArrayBuffer>("read_picked_cmyk_profile", { limit: max_cmyk_profile_bytes() }));
    picked = { name, bytes };
  } catch (error) {
    return failure(error);
  }
  const refusal = session.load_cmyk_profile(picked.bytes, picked.name);
  if (refusal !== "") {
    return refusal;
  }
  stored = picked;
  try {
    await invoke("write_cmyk_profile", { name: picked.name }, picked.bytes);
  } catch {
    // Kept for this run; the next start has no copy.
  }
  return "";
}

/** Forget profile: the plain formula again, the kept copy removed. */
export async function forgetCmykProfile(session: WasmSession): Promise<void> {
  if (!session.forget_cmyk_profile()) {
    return;
  }
  stored = null;
  try {
    await invoke("forget_cmyk_profile");
  } catch {
    // The copy stays; the next start reads it again.
  }
}
