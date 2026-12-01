// The maker's CNC tool library (`specs/0161-cnc-output` criterion 67, `adrs.md` CN23). The host
// only moves text (Tauri commands on the desktop, `localStorage` in the browser under
// `curvyo.tools/<id>`); `curvyo-cnc-core` parses and writes inside each session. Read once before
// the first session; every new session gets them; each change the session makes comes back as
// writes the host performs here, after which the list is read again (as generator presets are).
import type { WasmSession } from "@/lib/editorSession";
import { invoke } from "@/platform/host";

interface RecordText {
  name: string;
  text: string;
}

/** One pending host write of the session. */
interface ToolWrite {
  op: "write" | "remove";
  id: string;
  text?: string;
}

let records: RecordText[] = [];
let loading: Promise<void> | null = null;

async function readAll(): Promise<void> {
  records = await invoke<RecordText[]>("list_tools").catch(() => []);
}

/** Reads the records once; an unreadable folder means none. */
export function cncToolsReady(): Promise<void> {
  loading ??= readAll();
  return loading;
}

/** Gives a session the kept records. */
export function applyCncTools(session: WasmSession): void {
  session.load_cnc_tools(JSON.stringify(records));
}

/** The writes in `text` (the session's JSON); none for anything that is not a list. */
export function decodeToolWrites(text: string): ToolWrite[] {
  try {
    const parsed: unknown = JSON.parse(text);
    return Array.isArray(parsed) ? (parsed as ToolWrite[]) : [];
  } catch {
    return [];
  }
}

/** Performs the session's pending writes in order, then reads the list again into the session.
 * `onDone` runs once the list was read again. The reason of the first failed write, else `null`. */
export async function flushCncToolWrites(session: WasmSession, onDone?: () => void): Promise<string | null> {
  const writes = decodeToolWrites(session.take_cnc_tool_writes());
  if (writes.length === 0) {
    return null;
  }
  let failure: string | null = null;
  for (const write of writes) {
    try {
      if (write.op === "write") {
        await invoke("write_tool", { id: write.id, text: write.text });
      } else {
        await invoke("remove_tool", { id: write.id });
      }
    } catch {
      failure ??= "Could not save the tool.";
    }
  }
  await readAll();
  applyCncTools(session);
  onDone?.();
  return failure;
}
