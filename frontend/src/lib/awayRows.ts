// The documents of the open workspace that are not on this device (`specs/yccg-cloud` ux-notes
// 20.2, 20.3), as the session's disk plan names them: which document a row is, its size and time,
// and the newest of them. Pure and free of imports so the node tests run it; `useSharedTree`
// fills it, `useCloudOpen` reads it.

/** One document the plan names `away` (`workspace_disk_plan`'s `away` entries). */
export interface AwayDocument {
  document: string;
  path: string[];
  modified: number | null;
  bytes: number | null;
}

/** Reads the plan's `away` list; anything malformed is left out. */
export function parseAway(value: unknown): AwayDocument[] {
  if (!Array.isArray(value)) {
    return [];
  }
  return value.filter(
    (a): a is AwayDocument =>
      typeof a?.document === "string" &&
      Array.isArray(a?.path) &&
      a.path.every((p: unknown) => typeof p === "string") &&
      (a.modified === null || typeof a.modified === "number") &&
      (a.bytes === null || typeof a.bytes === "number"),
  );
}

/** The away documents of the workspace open now, by file path. */
export class AwayRows {
  private byPath = new Map<string, AwayDocument>();
  private workspace = "";

  /** The plan of `workspace` named these. */
  set(workspace: string, away: readonly AwayDocument[]): void {
    this.workspace = workspace;
    this.byPath = new Map(away.map((a) => [a.path.join("/"), a]));
  }

  /** The away document at `path` of `workspace`, `null` when it is here. */
  at(workspace: string, path: readonly string[]): AwayDocument | null {
    return workspace === this.workspace ? (this.byPath.get(path.join("/")) ?? null) : null;
  }

  /** The most recently changed away document of `workspace` (by the list's time). */
  newest(workspace: string): AwayDocument | null {
    if (workspace !== this.workspace) {
      return null;
    }
    let best: AwayDocument | null = null;
    for (const a of this.byPath.values()) {
      if (best === null || (a.modified ?? 0) > (best.modified ?? 0)) {
        best = a;
      }
    }
    return best;
  }

  /** Whether `workspace`'s plan was seen. */
  knows(workspace: string): boolean {
    return workspace !== "" && workspace === this.workspace;
  }
}

/** The page's one view of the open workspace's away documents. */
export const awayRows = new AwayRows();
