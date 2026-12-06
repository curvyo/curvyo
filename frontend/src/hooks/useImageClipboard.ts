import { useEffect, useRef } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import type { ImportFile } from "@/hooks/useProject";
import { type ClipboardFile, keepsClipboard, pastedName, pickPasted } from "@/lib/imageClipboard";
import { resolveLocalFiles } from "@/platform/localFiles";
import { clipboard_notice, paste_rank } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The files of a paste event: its file items, else its file list. */
function clipboardFiles(data: DataTransfer | null): File[] {
  if (!data) {
    return [];
  }
  const items = Array.from(data.items)
    .filter((item) => item.kind === "file")
    .map((item) => item.getAsFile())
    .filter((file): file is File => file !== null);
  return items.length > 0 ? items : Array.from(data.files);
}

/** Whether the page lets the session take a chord now: no dialog, nothing typed into. */
function pageAllows(): boolean {
  return !document.querySelector('[role="alertdialog"]') && !keepsClipboard(document.activeElement);
}

/**
 * Ctrl+V for pictures and for the held copy of objects (`specs/0087-image-clipboard-and-drop`
 * criteria 1 to 16, `specs/0175-editing-basics` criterion 13, ADR 0113 decision 4). A paste is
 * read from the page's `paste` event, which needs no permission: the session picks the source by
 * the clipboard text and the best picture rank (the held copy when the text is its marker, else
 * the best image file imported under the last pointer position, else "Nothing to paste.").
 * Ctrl+C is the key path's (`useEditorSession`): it writes the marker or the `0087` PNG. A text
 * field and the text editor keep both keys. On the desktop, a clipboard without an image whose
 * text names local files (a file manager's copy) pastes those files, read by the host
 * (criterion 6, lead decision 2026-10-29).
 */
export function useImageClipboard(
  editor: EditorSession,
  pasteImage: (file: ImportFile, at: { x: number; y: number } | null) => void,
  pasteFiles: (files: ImportFile[], at: { x: number; y: number } | null) => void,
) {
  const depsRef = useRef({ editor, pasteImage, pasteFiles });
  useEffect(() => {
    depsRef.current = { editor, pasteImage, pasteFiles };
  });

  useEffect(() => {
    const notice = (text: string, alert = false) =>
      depsRef.current.editor.showHistoryNotice(text, alert ? 5000 : undefined, "canvas", alert ? "alert" : "status");
    const blocked = () => document.documentElement.hasAttribute("aria-busy");

    const onPaste = (event: ClipboardEvent) => {
      const { editor } = depsRef.current;
      const session = editor.getSession();
      if (!session || keepsClipboard(event.target) || !pageAllows() || !session.clipboard_allowed(blocked())) {
        return;
      }
      event.preventDefault();
      // Read now: the pointer may move while the files are read.
      const at = editor.lastCanvasPointer();
      const files = clipboardFiles(event.clipboardData);
      let text = "";
      try {
        text = event.clipboardData?.getData("text/plain") ?? "";
      } catch {
        text = "";
      }
      void Promise.all(
        files.map(
          async (file): Promise<ClipboardFile> => ({
            name: file.name,
            type: file.type,
            bytes: new Uint8Array(await file.arrayBuffer().catch(() => new ArrayBuffer(0))),
          }),
        ),
      ).then((read) => {
        const picked = pickPasted(read, (file) => paste_rank(file.bytes, file.type));
        const rank = picked ? paste_rank(picked.bytes, picked.type) : 0;
        const now = depsRef.current.editor.getSession();
        if (!now) {
          return;
        }
        // The last copy wins: the marker of a copy of Curvyo's own, else a picture, else nothing.
        const source = now.paste_source(text, rank);
        if (source === "held") {
          now.paste_held();
          depsRef.current.editor.afterClipboardPaste();
          return;
        }
        if (picked && source === "picture") {
          depsRef.current.pasteImage({ name: pastedName(picked.name), bytes: picked.bytes }, at);
          return;
        }
        void resolveLocalFiles("paste").then((local) => {
          if (local.length > 0) {
            depsRef.current.pasteFiles(local, at);
          } else {
            notice(clipboard_notice("nothing", ""));
          }
        });
      });
    };

    document.addEventListener("paste", onPaste);
    return () => {
      document.removeEventListener("paste", onPaste);
    };
  }, []);
}
