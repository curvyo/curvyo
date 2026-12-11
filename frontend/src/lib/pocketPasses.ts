// A CNC Pocket's passes as the session sends them (`specs/0161-cnc-output` UX 30.2, 30.3).

/** One pass of a Pocket as the session sends it (`0161` UX 30.2, 30.3). */
export interface PocketPass {
  index: number;
  name: string;
  kind: "clear" | "edge";
  tool: string;
  toolKind: string;
  /** "Flat 10 mm · −0.5 mm" or "Ball 6 mm · R 3 mm". */
  detail: string;
  /** "Edge radius R 3 mm, from the tool" on an Edge radius pass with a ball end mill. */
  edgeLine: string | null;
  edgeDepth: string | null;
  /** Whether the pass has a Depth of its own (pass 1's is the operation's). */
  depthOwn: boolean;
  maxDepth: number;
  numbers: Record<string, unknown>;
  tools: { id: string; name: string; line2: string }[];
}

/** The passes in `value`, `[]` when absent (an older session). */
export function pocketPassesOf(value: unknown): PocketPass[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((p): p is Record<string, unknown> => typeof p === "object" && p !== null)
    .map((p) => ({
      index: Number(p.index ?? 0),
      name: String(p.name ?? ""),
      kind: p.kind === "edge" ? "edge" : "clear",
      tool: String(p.tool ?? ""),
      toolKind: String(p.toolKind ?? "flat"),
      detail: String(p.detail ?? ""),
      edgeLine: typeof p.edgeLine === "string" ? p.edgeLine : null,
      edgeDepth: typeof p.edgeDepth === "string" ? p.edgeDepth : null,
      depthOwn: p.depthOwn === true,
      maxDepth: Number(p.maxDepth ?? 0),
      numbers: typeof p.numbers === "object" && p.numbers !== null ? (p.numbers as Record<string, unknown>) : {},
      tools: Array.isArray(p.tools)
        ? p.tools
            .filter((t): t is Record<string, unknown> => typeof t === "object" && t !== null)
            .map((t) => ({ id: String(t.id ?? ""), name: String(t.name ?? ""), line2: String(t.line2 ?? "") }))
        : [],
    }));
}

/**
 * The page's own ids of a Pocket's passes, by list position (the file has none, `0161` CN57):
 * they follow a move, a delete and an add, so a row's key, fold and focus stay with its pass.
 * `next` makes a fresh id.
 */
export function passIdsAfter(
  ids: readonly number[],
  edit: { kind: "move"; from: number; to: number } | { kind: "delete"; at: number },
): number[] {
  const out = [...ids];
  if (edit.kind === "move") {
    const [moved] = out.splice(edit.from, 1);
    if (moved !== undefined) out.splice(edit.to, 0, moved);
  } else {
    out.splice(edit.at, 1);
  }
  return out;
}

/** `ids` fitted to `count` passes: kept as they are when the count matches, new ids appended for
 * added passes, the tail dropped for removed ones (an undo or another device). */
export function passIdsFor(ids: readonly number[], count: number, next: () => number): number[] {
  if (ids.length === count) return [...ids];
  if (ids.length > count) return ids.slice(0, count);
  return [...ids, ...Array.from({ length: count - ids.length }, next)];
}
