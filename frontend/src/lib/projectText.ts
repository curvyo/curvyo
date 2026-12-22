// The words and small rules of the project in the page (`specs/0051-sidebar-and-no-menu/`
// criteria 16, 19, 25, 30): the file name of a path, the status line, the sentence of the
// unsaved-changes check, the notice after a save and the window title. Pure, so
// `tests/projectText.test.ts` covers it.

/** What a replacing action does, in the words of the check's sentence. */
export type ReplacingKind =
  | "new"
  | "open"
  | "close"
  | "quit"
  | "handover"
  | "join"
  // `specs/0095-workspace`: a click on another document of the workspace, Open workspace or a
  // recent one over an open workspace, Close workspace, Delete of the open document.
  | "switch"
  | "open-workspace"
  | "close-workspace"
  | "delete-open"
  // Share workspace closes the open document while it prepares every file (criterion 25).
  | "share-workspace"
  // `specs/0136-autosave-and-restore`: Restore of a recovery copy replaces the open project.
  | "restore"
  // `specs/yccg-cloud` b1: Sign in leaves the page for the provider's own (ux-notes 14.2).
  | "sign-in";

/** The file name of a path, either separator, without the folders. */
export function baseName(path: string): string {
  // A trailing separator is not a name of its own: "dir/" is "dir".
  const parts = path.split(/[\\/]/).filter((part) => part !== "");
  return parts[parts.length - 1] ?? path;
}

/** The name the project block shows. */
export function projectName(fileName: string | null): string {
  return fileName === null || fileName === "" ? "Untitled" : fileName;
}

/** The status line under the name: "File missing" once another program removed the open file
 * (`specs/0095-workspace` criterion 7), "Unsaved changes" while dirty, `inSync` (the word "In
 * sync", given only for a cloud document the room has every edit of, `specs/yccg-cloud` ux-notes
 * 18.14), otherwise whether the project has a saved file to compare with. */
export function projectStatus(
  fileName: string | null,
  dirty: boolean,
  missing = false,
  deleted = "",
  viewOnly = false,
  inSync = "",
): string {
  if (deleted !== "") {
    return deleted;
  }
  if (missing) {
    return "File missing";
  }
  if (viewOnly) {
    return "View only";
  }
  if (dirty) {
    return "Unsaved changes";
  }
  if (inSync !== "") {
    return inSync;
  }
  return fileName === null ? "Not saved yet" : "No changes since the last save";
}

const ENDS: Record<ReplacingKind, string> = {
  new: "start a new project",
  open: "open another project",
  handover: "open another project",
  join: "open another project",
  close: "close it",
  quit: "quit",
  switch: "open another document",
  "open-workspace": "open another workspace",
  "close-workspace": "close the workspace",
  "delete-open": "delete it",
  "share-workspace": "share the workspace",
  restore: "restore it",
  "sign-in": "sign in",
};

/** The sentence of the inline check: what is at stake, what each answer does and that discarding
 * cannot be taken back. */
export function checkSentence(fileName: string | null, kind: ReplacingKind, restoring?: string): string {
  const subject =
    fileName === null ? "This project has" : `${shortName(fileName, SENTENCE_NAME_MAX)} has`;
  // A Restore names the copy it would open ("... before you restore Poster.curvyo?").
  const ends = kind === "restore" && restoring ? `restore ${shortName(restoring, SENTENCE_NAME_MAX)}` : ENDS[kind];
  return `${subject} unsaved changes. Save them before you ${ends}? Discarded changes cannot be brought back.`;
}

/** The longest name the check's sentence shows whole: the sentence keeps within the four lines
 * reserved for it. */
const SENTENCE_NAME_MAX = 40;

/** `name`, cut in the middle with an ellipsis when it is longer than `max`; the end
 * (the extension) stays. */
function shortName(name: string, max: number): string {
  if (name.length <= max) {
    return name;
  }
  const tail = name.slice(-12);
  return `${name.slice(0, max - tail.length - 1)}…${tail}`;
}

/** The name the browser's title gives the open project: "Box job / Sides / Lid" for a document of
 * a workspace (`info.path` is its place, "Box job/Sides/Lid.curvyo"), otherwise its file name; the
 * desktop builds the same title in `title_name` of `curvyo-app` (`specs/0095-workspace` criterion
 * 11, `specs/yccg-cloud` ux-notes 18.1). */
export function titleNameOf(fileName: string | null, workspacePath: string | null): string | null {
  if (workspacePath === null || !workspacePath.includes("/")) {
    return fileName;
  }
  return workspacePath
    .split("/")
    .map((part, index, parts) => (index === parts.length - 1 ? part.replace(/\.curvyo$/i, "") : part))
    .join(" / ");
}

/** The window title, and the page title in the browser: "Curvyo", "<file> — Curvyo", and a
 * leading asterisk while the project has unsaved changes. The same rule as `window_title` in
 * `curvyo-app`. */
export function projectTitle(fileName: string | null, dirty: boolean, viewOnly = false): string {
  const marker = dirty ? "*" : "";
  const named = fileName === null || fileName === "";
  if (viewOnly) {
    return named ? "Curvyo (view only)" : `${fileName} (view only) — Curvyo`;
  }
  return named ? `${marker}Curvyo` : `${marker}${fileName} — Curvyo`;
}
