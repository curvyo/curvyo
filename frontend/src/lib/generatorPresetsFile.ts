// The maker's generator presets (ADR 0105 decisions 1 and 9, `specs/0151-generator-ui-polish`
// slice 3). The host only moves text (Tauri commands on the desktop, `localStorage` in the
// browser); `curvyo-ui-core` parses and writes inside each session. Read once before the first
// session; every new session gets them; each change the session makes comes back as writes the
// host performs here, after which the list is read again (as machine profiles are).
import type { WasmSession } from "@/lib/editorSession";
import { decodePresetWrites } from "@/lib/generatorPresetsView";
import { invoke } from "@/platform/host";

interface RecordText {
  name: string;
  text: string;
}

let records: RecordText[] = [];
let loading: Promise<void> | null = null;

async function readAll(): Promise<void> {
  records = await invoke<RecordText[]>("list_generator_presets").catch(() => []);
}

/** Reads the records once; an unreadable folder means none. */
export function generatorPresetsReady(): Promise<void> {
  loading ??= readAll();
  return loading;
}

/** Gives a session the kept records. */
export function applyGeneratorPresets(session: WasmSession): void {
  session.load_generator_presets(JSON.stringify(records));
}

/** Performs the session's pending writes in order, then reads the list again into the session.
 * The reason of the first failed write ("Could not save the preset." when the host gives none),
 * else `null`. */
export async function flushGeneratorPresetWrites(session: WasmSession): Promise<string | null> {
  const writes = decodePresetWrites(session.take_generator_preset_writes());
  if (writes.length === 0) {
    return null;
  }
  let failure: string | null = null;
  for (const write of writes) {
    try {
      if (write.op === "write") {
        await invoke("write_generator_preset", { id: write.id, text: write.text });
      } else {
        await invoke("remove_generator_preset", { id: write.id });
      }
    } catch {
      failure ??= "Could not save the preset.";
    }
  }
  await readAll();
  applyGeneratorPresets(session);
  return failure;
}
