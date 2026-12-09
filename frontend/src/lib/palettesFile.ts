// The maker's palettes and colour history (ADR 54aq, `specs/0022-color-management`). The host only
// moves text (Tauri commands on the desktop, `localStorage` in the browser); `curvyo-ui-core` parses
// and writes inside each session. Read once before the first session; every new session gets them;
// each change the session makes comes back as writes the host performs here, after which the
// lists are read again (as the generator presets are). The history is recorded as read, put first,
// write on the stored text (ADR 54aq decision 9), never as a dump of the session's copy.
import type { WasmSession } from "@/lib/editorSession";
import { invoke } from "@/platform/host";

interface RecordText {
  name: string;
  text: string;
}

interface Stored {
  files: RecordText[];
  /** The format 1 records, read for the migration only. */
  legacy: RecordText[];
  /** The migration marker exists. */
  migrated: boolean;
  choice: string | null;
  history: string;
}

const EMPTY: Stored = { files: [], legacy: [], migrated: true, choice: null, history: "" };
let stored: Stored = EMPTY;
let loading: Promise<void> | null = null;
/** The writes of one flush run one after another (two flushes could interleave a history merge). */
let queue: Promise<unknown> = Promise.resolve();

async function readAll(): Promise<void> {
  const [files, legacy, marker, choice, history] = await Promise.all([
    invoke<RecordText[]>("list_palettes").catch(() => []),
    invoke<RecordText[]>("list_legacy_palettes").catch(() => []),
    invoke<string | null>("read_palette_store_marker").catch(() => null),
    invoke<string | null>("read_palette_choice").catch(() => null),
    invoke<string | null>("read_colour_history").catch(() => null),
  ]);
  stored = { files, legacy, migrated: marker !== null, choice, history: history ?? "" };
}

/** Reads the records once; an unreadable folder means none. */
export function palettesReady(): Promise<void> {
  loading ??= readAll();
  return loading;
}

/** Gives a session the kept records. */
export function applyPalettes(session: WasmSession): void {
  session.load_palettes(
    JSON.stringify({ files: stored.files, legacy: stored.legacy, migrated: stored.migrated, choice: stored.choice }),
  );
  session.load_colour_history(stored.history);
}

interface Write {
  op: "write" | "remove" | "choice" | "history" | "marker";
  id?: string;
  text?: string;
  hex?: string;
}

function decodeWrites(text: string): Write[] {
  try {
    const value: unknown = JSON.parse(text);
    return Array.isArray(value) ? (value as Write[]) : [];
  } catch {
    return [];
  }
}

/** The sentence of a refused write, by what the host said. */
export function refusalText(error: unknown): string {
  const named = error instanceof DOMException ? error.name : "";
  return named === "QuotaExceededError" || /quota/i.test(String(error))
    ? "Not saved: browser storage is full."
    : "Not saved.";
}

/** What a flush did: whether it wrote anything, and the sentence of the first refused palette write
 * (a refused history write shows nothing: the entry is kept for the run). */
export interface FlushResult {
  wrote: boolean;
  failure: string | null;
}

/** Performs the session's pending writes in order, then reads the lists again into the session
 * (which also takes a refused edit back). */
export function flushPaletteWrites(session: WasmSession, reread = false): Promise<FlushResult> {
  const run = async (): Promise<FlushResult> => {
    const writes = decodeWrites(session.take_palette_writes());
    if (writes.length === 0 && !reread) {
      return { wrote: false, failure: null };
    }
    let failure: string | null = null;
    for (const write of writes) {
      try {
        if (write.op === "write") {
          await invoke("write_palette", { id: write.id, text: write.text });
        } else if (write.op === "remove") {
          await invoke("remove_palette", { id: write.id });
        } else if (write.op === "marker") {
          // After the store files: a failed file write leaves the marker off, so the next start tries again.
          if (failure === null) {
            await invoke("write_palette_store_marker");
          }
        } else if (write.op === "choice") {
          await invoke("write_palette_choice", { text: write.text });
        } else {
          // A read that failed is not "no file": the write is skipped and the entry stays
          // unsaved in the session (ADR 54aq decision 10).
          const text = await invoke<string | null>("read_colour_history");
          const merged = session.merge_colour_history(text ?? "", write.hex ?? "");
          if (merged !== "") {
            await invoke("write_colour_history", { text: merged });
            session.colour_history_saved();
          }
        }
      } catch (error) {
        if (write.op !== "history") {
          failure ??= refusalText(error);
        }
      }
    }
    await readAll();
    applyPalettes(session);
    return { wrote: true, failure };
  };
  const next = queue.then(run, run);
  queue = next.catch(() => null);
  return next;
}

/** Reads the host's lists again into the session: done whenever a colour block tab is shown, so
 * another window's palettes and history show (ADR 54aq decision 9). It runs behind the pending
 * writes, so an edit made a moment ago is not read back stale. */
export async function refreshPalettes(session: WasmSession): Promise<void> {
  await flushPaletteWrites(session, true);
}
