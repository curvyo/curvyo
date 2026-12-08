// The File tab's recent documents list (`specs/39n4-recent-documents`): the row as the host
// sends it and the words a row shows. The list's rules live in `curvyo-storage-io`.

/** One recent document as `recent_documents` returns it. */
export interface RecentDocumentData {
  name: string;
  folder: string;
  path: string;
  found: boolean;
}

/** The grey second line of a row: the folder, or "Not found" when the file is gone. */
export function recentDocumentLine(row: RecentDocumentData): string {
  return row.found ? row.folder : "Not found";
}

/** The accessible name of a row's open button. */
export function recentDocumentLabel(row: RecentDocumentData): string {
  return row.found ? `${row.name}, ${row.folder}` : `${row.name}, not found`;
}

/** The accessible name and tooltip of a row's remove button. */
export function removeRecentLabel(row: RecentDocumentData): string {
  return `Remove ${row.name} from recent`;
}

/** Whether pressing the row opens it; a missing file does nothing and offers Remove instead. */
export function opensRecentDocument(row: RecentDocumentData): boolean {
  return row.found;
}
