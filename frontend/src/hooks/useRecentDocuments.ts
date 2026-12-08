import { useCallback, useEffect, useState } from "react";

import type { RecentDocumentData } from "@/lib/recentDocuments";
import { invoke, isTauri } from "@/platform/host";

export interface RecentDocumentsApi {
  rows: RecentDocumentData[];
  /** Opens row `index`; the open then runs the unsaved-changes check like Open does. */
  open: (index: number) => void;
  remove: (index: number) => void;
  clear: () => void;
}

/**
 * The recent documents of the File tab (`specs/39n4-recent-documents`): read whenever `reloadKey` changes: the File tab shows, or the open file's path changes (a document
 * opened or saved is first in the list).
 * The desktop build only; the browser build has no path and shows nothing.
 */
export function useRecentDocuments(reloadKey: string): RecentDocumentsApi {
  const [rows, setRows] = useState<RecentDocumentData[]>([]);

  useEffect(() => {
    if (!isTauri) {
      return;
    }
    void invoke<RecentDocumentData[]>("recent_documents")
      .then(setRows)
      .catch(() => setRows([]));
  }, [reloadKey]);

  const open = useCallback((index: number) => {
    void invoke("open_recent_document", { index }).catch(() => undefined);
  }, []);
  const remove = useCallback((index: number) => {
    void invoke<RecentDocumentData[]>("remove_recent_document", { index })
      .then(setRows)
      .catch(() => undefined);
  }, []);
  const clear = useCallback(() => {
    void invoke("clear_recent_documents")
      .then(() => setRows([]))
      .catch(() => undefined);
  }, []);
  return { rows, open, remove, clear };
}
