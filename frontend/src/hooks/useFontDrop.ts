// Font files dropped on the Fonts tab (`specs/0075-font-library` criterion 24, UX notes §4): the
// page's drop events in both builds; the desktop window hands every drop to the page
// (`dragDropEnabled: false`, `specs/0087-image-clipboard-and-drop` criterion 19). A drag that
// carries no files shows nothing. A dropped folder (an Ink/Stitch font, `specs/0160-embroidery`
// UX notes 27.3) is handed with the files directly in it.
import { useEffect, useState } from "react";

/** A dropped folder: its name and the files directly in it. */
export interface DroppedFolder {
  name: string;
  files: { path: string; file: File }[];
}

/** The files directly in the folder `entry`. */
async function folderFiles(entry: FileSystemDirectoryEntry): Promise<DroppedFolder> {
  const reader = entry.createReader();
  const entries: FileSystemEntry[] = [];
  for (;;) {
    const batch = await new Promise<FileSystemEntry[]>((resolve) => reader.readEntries(resolve, () => resolve([])));
    if (batch.length === 0) {
      break;
    }
    entries.push(...batch);
  }
  const files = await Promise.all(
    entries
      .filter((e): e is FileSystemFileEntry => e.isFile)
      .map(
        (e) =>
          new Promise<{ path: string; file: File } | null>((resolve) =>
            e.file(
              (file) => resolve({ path: e.name, file }),
              () => resolve(null),
            ),
          ),
      ),
  );
  return { name: entry.name, files: files.filter((f): f is { path: string; file: File } => f !== null) };
}

export interface FontDrop {
  /** Files are dragged over the tab's body. */
  over: boolean;
  /** The drag handlers for the body. */
  handlers: {
    onDragOver: (event: React.DragEvent) => void;
    onDragLeave: (event: React.DragEvent) => void;
    onDrop: (event: React.DragEvent) => void;
  };
}

function hasFiles(event: React.DragEvent): boolean {
  return Array.from(event.dataTransfer.types).includes("Files");
}

export function useFontDrop(
  bodyRef: React.RefObject<HTMLElement | null>,
  onDrop: (dropped: { files: File[]; folders?: DroppedFolder[] }) => void,
): FontDrop {
  const [over, setOver] = useState(false);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOver(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return {
    over,
    handlers: {
      onDragOver: (event) => {
        if (hasFiles(event)) {
          // Taken here: the page's refusal of drops outside the canvas does not see it.
          event.preventDefault();
          event.stopPropagation();
          event.dataTransfer.dropEffect = "copy";
          setOver(true);
        }
      },
      onDragLeave: (event) => {
        if (!bodyRef.current?.contains(event.relatedTarget as Node | null)) {
          setOver(false);
        }
      },
      onDrop: (event) => {
        if (!hasFiles(event)) {
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        setOver(false);
        // Entries are only readable during the event: take them now, read them after.
        const directories = Array.from(event.dataTransfer.items)
          .map((item) => item.webkitGetAsEntry?.() ?? null)
          .filter((entry): entry is FileSystemDirectoryEntry => entry?.isDirectory ?? false);
        const files = Array.from(event.dataTransfer.files);
        if (directories.length === 0) {
          onDrop({ files });
          return;
        }
        const names = new Set(directories.map((d) => d.name));
        void Promise.all(directories.map(folderFiles)).then((folders) =>
          onDrop({ files: files.filter((file) => !names.has(file.name)), folders }),
        );
      },
    },
  };
}
