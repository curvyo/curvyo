// The holder's sweep and stored marks of a shared workspace (`specs/yccg-cloud/adrs.md` note
// 2026-12-17 "c1: stored means acknowledged", S1 and S6): after its link's first catch-up the
// workspace's holder (the editor or the background runner) reads every document the session lists
// once and sends what the room has not acknowledged; a document the room acknowledged while it was
// not open gets the acknowledgement written into its file. Both run on the holder's one write
// chain. Every rule is Rust's; this reads and writes. Pure and free of imports so the node tests
// run it.

/** The parts of a workspace session the sweep uses (`WasmSession`). */
export interface SweepSession {
  workspace_sweep_due(): string;
  workspace_send_unsent(document: string, file: Uint8Array): void;
  workspace_swept(document: string): void;
  workspace_stored_documents(): string;
  workspace_mark_stored(document: string, file: Uint8Array): Uint8Array | undefined;
  workspace_stored_written(document: string): void;
  workspace_document_place(document: string): string;
}

/** Where a document's file lies, as the host reads and writes it. */
export type SweepPlace = { kind: "file"; path: string[] } | { kind: "deleted" } | { kind: "unknown" };

/** The holder's files. */
export interface SweepFiles {
  place: (raw: string) => SweepPlace;
  read: (place: SweepPlace, document: string) => Promise<Uint8Array | null>;
  write: (place: SweepPlace, document: string, bytes: Uint8Array) => Promise<boolean>;
}

/** Sends what each due document's file has not had acknowledged; each is reported swept, also
 * when it cannot be read or sent (a later reload sweeps again). `live` says whether `session` may
 * still be called. */
export async function sweepUnsent(session: SweepSession, files: SweepFiles, live: () => boolean): Promise<void> {
  const due = JSON.parse(session.workspace_sweep_due()) as { document: string; path: string[] }[];
  for (const { document, path } of due) {
    const file = await files.read({ kind: "file", path }, document);
    if (!live()) {
      return;
    }
    if (file) {
      try {
        session.workspace_send_unsent(document, file);
      } catch {
        // Refused here (too large, a document that cannot be shared): it stays unsent.
      }
    }
    session.workspace_swept(document);
  }
}

/** Writes the room's acknowledgements into the files that lack them: each file is read now, so
 * a file that changed meanwhile keeps its changes and only its acknowledged version moves. */
export async function writeStoredMarks(session: SweepSession, files: SweepFiles, live: () => boolean): Promise<void> {
  const stored = JSON.parse(session.workspace_stored_documents()) as string[];
  for (const document of stored) {
    const place = files.place(session.workspace_document_place(document));
    if (place.kind === "unknown") {
      continue;
    }
    const file = await files.read(place, document);
    if (!live() || !file) {
      if (!live()) {
        return;
      }
      continue;
    }
    let marked: Uint8Array | undefined;
    try {
      marked = session.workspace_mark_stored(document, file);
    } catch {
      continue;
    }
    if (marked && !(await files.write(place, document, marked))) {
      continue;
    }
    if (!live()) {
      return;
    }
    session.workspace_stored_written(document);
  }
}
