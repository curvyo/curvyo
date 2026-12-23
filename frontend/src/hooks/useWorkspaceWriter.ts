// The files of a shared workspace's documents that are not open (`specs/0095-workspace`
// criteria 31 and 32, ADR 0037 decision 8): the session's background records go to the writer's
// worker, which asks for a due document's file and hands back the written bytes; a workspace
// snapshot the room asked for is built from the files once they hold every record it covers.

import { type MutableRefObject, useCallback, useEffect, useRef } from "react";

import { BackgroundWriterLink, type WriterItem, type WriterResponse, writtenFile } from "@/lib/backgroundWriterJobs";
import { mintPeerId } from "@/lib/editorSession";
import { type DocumentPlace, parsePlace } from "@/lib/sharedTree";
import { answerBytes } from "@/lib/binaryArgs";
import { type SweepFiles, sweepUnsent, writeStoredMarks } from "@/lib/unsentSweep";
import { openTarget } from "@/lib/openTarget";
import { SNAPSHOT_RETRY_MS, type SnapshotEntry, snapshotFiles } from "@/lib/snapshotFiles";
import { settled } from "@/lib/workspaceResume";
import { reportWritten } from "@/lib/writtenReport";
import { invoke } from "@/platform/host";
import type { WasmSession } from "@/wasm-bindings/curvyo_editor_wasm.js";

function random(length: number): Uint8Array {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

/** A pause of `ms` milliseconds. */
function wait(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

/** A document's file at its place, `null` when there is none. */
async function readPlace(place: DocumentPlace, document: string): Promise<Uint8Array<ArrayBuffer> | null> {
  const read =
    place.kind === "file"
      ? invoke<ArrayBuffer>("read_workspace_document", { path: place.path })
      : invoke<ArrayBuffer>("read_deleted_document", { document });
  return read.then(answerBytes, () => null);
}

/** Writes a document's bytes at its place; whether it was written. A created file is new (it
 * never replaces another one). */
async function writePlace(place: DocumentPlace, document: string, bytes: Uint8Array, created: boolean): Promise<boolean> {
  const write =
    place.kind === "deleted"
      ? invoke("write_deleted_document", { document }, bytes)
      : place.kind === "file" && created
        ? invoke("apply_workspace_op", { op: { kind: "create-document", path: place.path } }, bytes)
        : place.kind === "file"
          ? invoke("replace_workspace_document", { path: place.path }, bytes)
          : Promise.reject(new Error("no place"));
  return write.then(
    () => true,
    () => false,
  );
}

export interface WorkspaceWriterApi {
  /** Hands `session`'s background records on and builds a snapshot that is ready. */
  pump: (session: WasmSession) => void;
  /** Ends the worker (the workspace closed). */
  stop: () => void;
}

export function useWorkspaceWriter(
  getSession: () => WasmSession | null,
  drive: (session: WasmSession) => void,
  writingRef: MutableRefObject<Promise<void>>,
  notice: (text: string) => void,
): WorkspaceWriterApi {
  /** The background writer's worker (criterion 32), started with the first record. */
  const writerRef = useRef<BackgroundWriterLink | null>(null);
  /** A workspace snapshot being built from the files. */
  const buildingRef = useRef(false);
  /** A refused snapshot build (a listed file missing) tries again from this time (Unix ms). */
  const snapshotRetryAtRef = useRef(0);
  /** A sweep pass on the write chain, and when the last one started (ms). */
  const sweepingRef = useRef(false);
  const sweptAtRef = useRef(0);
  const failedRef = useRef(new Set<string>());

  /** The worker's answers: it asks for a due document's file and hands back the written bytes.
   * A document with no file here yet is built from its records (criterion 35); a deleted one
   * keeps its copy in the marker directory (criterion 40). */
  const onWriterAnswer = useCallback(
    (answer: WriterResponse) => {
      const link = writerRef.current;
      if (!link) {
        return;
      }
      const { document } = answer as { document?: string };
      if (answer.type === "need" && document) {
        const session = getSession();
        // The open document is never written in the background (its session holds the records).
        if (!session?.workspace_may_write(document)) {
          link.send({ type: "skip", document });
          return;
        }
        const place = parsePlace(session.workspace_document_place(document));
        if (place.kind === "unknown") {
          // The list does not name it yet: its records wait.
          link.send({ type: "later", document });
          return;
        }
        const workspace = session.workspace_id_hex();
        // Read from the workspace open now only (c1 UX pass 5, N20).
        const ticket = openTarget.ticket();
        if (ticket === null) {
          link.send({ type: "later", document });
          return;
        }
        void readPlace(place, document).then((file) => {
          if (!openTarget.holds(ticket)) {
            link.send({ type: "later", document });
          } else if (file) {
            link.send({ type: "file", document, workspace, bytes: file }, [file.buffer]);
          } else {
            link.send({ type: "create", document, workspace });
          }
        });
      } else if (answer.type === "written") {
        failedRef.current.delete(answer.document);
        const ticket = openTarget.ticket();
        writingRef.current = writingRef.current.then(async () => {
          // `null` while a document is being attached: the link is with the session that comes.
          const session = await settled(getSession, wait);
          if (!openTarget.holds(ticket) || !session?.workspace_may_write(answer.document)) {
            // Not written (another workspace is opening, maybe cancelled): the records wait again.
            reportWritten(session, answer, false);
            return;
          }
          const place = parsePlace(session.workspace_document_place(answer.document));
          const bytes = writtenFile(session, answer.document, answer.bytes, answer.unsent,
            () => notice("A workspace update could not be sent; local changes remain unsent."));
          const wrote = await writePlace(place, answer.document, bytes, answer.created);
          reportWritten(await settled(getSession, wait), answer, wrote);
        });
      } else if (answer.type === "skipped" && answer.through >= 0) {
        // The open document's session holds these records itself.
        getSession()?.background_written(answer.document, answer.through);
      } else if (answer.type === "failed") {
        // The records stay waiting; what one of them builds on is fetched again (c1 fix round 7).
        const session = getSession();
        if (session) {
          session.background_write_failed(answer.document);
          drive(session);
        }
        if (answer.message && !failedRef.current.has(answer.document)) {
          failedRef.current.add(answer.document);
          notice(answer.message);
        }
      }
    },
    [drive, getSession, writingRef, notice],
  );

  /** Hands the session's background records to the worker. */
  const feedWriter = useCallback(
    (session: WasmSession) => {
      const items: WriterItem[] = [];
      for (let item = session.next_background_item(); item; item = session.next_background_item()) {
        items.push({ document: item.document, seq: item.seq, kind: item.kind, bytes: item.bytes });
        item.free();
      }
      if (items.length === 0) {
        return;
      }
      writerRef.current ??= new BackgroundWriterLink(mintPeerId(), (answer) => onWriterAnswerRef.current(answer));
      writerRef.current.send(
        { type: "records", items },
        items.map((item) => item.bytes.buffer),
      );
    },
    [],
  );
  const onWriterAnswerRef = useRef(onWriterAnswer);

  /** A workspace snapshot the room asked for, built from the files once they hold every record
   * it covers (ADR 0037 decision 8). */
  const buildSnapshot = useCallback(
    async (session: WasmSession) => {
      const wanted = session.workspace_snapshot_documents_json();
      const ticket = openTarget.ticket();
      buildingRef.current = true;
      try {
        const files = await snapshotFiles(JSON.parse(wanted) as SnapshotEntry[], (entry) =>
          readPlace(entry.path ? { kind: "file", path: entry.path } : { kind: "deleted" }, entry.document),
        );
        if (!files) {
          // A listed file is missing: no snapshot, which would drop that document (must 3).
          snapshotRetryAtRef.current = Date.now() + SNAPSHOT_RETRY_MS;
          return;
        }
        const current = getSession();
        // The maker opened another document meanwhile: the set changed; the next tick builds anew.
        if (
          !openTarget.holds(ticket) ||
          !current ||
          current.workspace_snapshot_ready() < 0 ||
          current.workspace_snapshot_documents_json() !== wanted
        ) {
          return;
        }
        for (const [document, bytes] of files) {
          current.add_workspace_snapshot_document(document, bytes);
        }
        current.finish_workspace_snapshot(random(16));
        drive(current);
      } finally {
        buildingRef.current = false;
      }
    },
    [drive, getSession],
  );

  useEffect(() => {
    onWriterAnswerRef.current = onWriterAnswer;
  });

  /** The holder's sweep and stored marks on the write chain (`specs/yccg-cloud/adrs.md` note
   * 2026-12-17, S1 and S6), at most every 250 ms, one pass at a time. */
  const sweep = useCallback(
    (session: WasmSession) => {
      const now = Date.now();
      if (sweepingRef.current || now - sweptAtRef.current < 250) {
        return;
      }
      sweepingRef.current = true;
      sweptAtRef.current = now;
      const files: SweepFiles = {
        place: (raw) => parsePlace(raw),
        read: (place, document) => (place.kind === "unknown" ? Promise.resolve(null) : readPlace(place, document)),
        write: (place, document, bytes) =>
          place.kind === "unknown" ? Promise.resolve(false) : writePlace(place, document, bytes, false),
      };
      // The files are the open workspace's while the ticket holds (c1 UX pass 5, N20).
      const ticket = openTarget.ticket();
      const live = () => getSession() === session && openTarget.holds(ticket);
      writingRef.current = writingRef.current
        .then(() => sweepUnsent(session, files, live))
        .then(() => (live() ? writeStoredMarks(session, files, live) : undefined))
        .then(() => (live() ? drive(session) : undefined))
        .catch(() => undefined)
        .finally(() => {
          sweepingRef.current = false;
        });
    },
    [drive, getSession, writingRef],
  );

  const pump = useCallback(
    (session: WasmSession) => {
      feedWriter(session);
      sweep(session);
      if (!buildingRef.current && Date.now() >= snapshotRetryAtRef.current && session.workspace_snapshot_ready() >= 0) {
        void buildSnapshot(session);
      }
    },
    [buildSnapshot, feedWriter, sweep],
  );

  const stop = useCallback(() => {
    writerRef.current?.stop();
    writerRef.current = null;
  }, []);

  return { pump, stop };
}
