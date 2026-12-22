// What a holder of a workspace tells its session once a file from the background writer's worker was
// written or not (`specs/yccg-cloud` c1 fix round 13, architect review 5 R11): the worker forgot the
// records with its answer, so a write that did not reach the file hands them out again. Free of
// imports so the node tests run it.

/** The parts of a workspace session the report goes to (`WasmSession`). */
export interface WrittenSession {
  background_written(document: string, through: number): void;
  workspace_stored_written(document: string): void;
  background_unwritten(document: string): void;
}

/** Reports the file of `answer.document` as written (`wrote`), or its records as still waiting. */
export function reportWritten(
  session: WrittenSession | null | undefined,
  answer: { document: string; through: number },
  wrote: boolean,
): void {
  if (wrote) {
    session?.background_written(answer.document, answer.through);
    session?.workspace_stored_written(answer.document);
  } else {
    session?.background_unwritten(answer.document);
  }
}
