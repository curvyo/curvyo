# Recent documents: a Recent list in the File tab

Status: Done (PR #647)
Priority: Should
Origin: Customer (2026-12-08, translated: "I also want recent documents and workspaces. Workspaces, I think, already work."). Related: `0051-sidebar-and-no-menu` (Open; recent documents were out of scope there), `0095-workspace` criterion 20 (recent workspaces, unchanged), `0137-document-library`.

## User value

As a maker who returns to the same few files I want the last documents I opened or saved one press away in the File tab, so that I do not browse the disk for them every time.

## What exists today

- Recent **workspaces** exist (`0095` criterion 20): `recent-workspaces.toml` in the app data directory, shown in the File tab's Workspace section. They already work and are not changed.
- Recent **documents** do not exist; `0051` put them out of scope.

## Acceptance criteria

1. Given the desktop app, then a list of recent documents is kept in `recent-documents.toml` in the app data directory, beside `recent-workspaces.toml`, in the same file family (TOML, `format = 1`). It is never sent anywhere and never synced.
2. Given a document opened by Open…, opened by the system (file association, drag onto the app), opened from a workspace's tree or opened from the Library (a file outside the open workspace), then it is first in the list.
3. Given a document saved with Save or Save as…, then its saved path is first in the list.
4. Given a document already in the list, then it moves to the first place and is not listed twice. Two spellings of one file (a `..` in the path, a symbolic link) are one entry: entries are compared by canonical path.
5. Given more than 10 documents, then the list keeps the 10 most recent **(Proposal)**; the oldest is dropped.
6. Given a path in the list whose file no longer exists, then it stays in the list and its row shows "Not found"; nothing is removed on its own.
7. Given a row's remove action, then that entry leaves the list; the file is not touched. Given Clear list, then the list is empty; no file is touched.
8. Given a file written by a newer build (`format` above 1), then it is read as no rows and never written over; a damaged file reads as empty and the next write replaces it.
9. Given the File tab on the desktop with at least one entry, then a "Recent" section sits directly below the file buttons (New, Open…, Save, Save as…, Close, Template), above Export SVG: a header with "Recent" and a "Clear list" text button, then one row per entry, most recent first. With no entry the section is not shown.
10. Given a row, then it shows the file name over the folder path (grey, shortened from the left) with a document icon and a remove button (X); the tooltip of the row is the full path. A missing file shows "Not found" in grey instead of the folder and its row is dimmed.
11. Given a press on a found row, then the document opens exactly as Open… does: on a project with unsaved changes the inline check (Cancel, Discard, Save) asks first, then the file replaces the project; a file that cannot be read raises the Open error dialog. A press on a missing row opens nothing and moves the focus to its remove button.
12. Given the app starts, then it opens nothing on its own: the list is shown, not applied.
13. Given the browser build, then the Recent section is not shown (it has no file path) **(Proposal)**; the browser's own file-handle list is not built.
14. Given a document of a workspace, then it appears in the list like any other (criterion 2) and the workspace stays in Recent workspaces unchanged.

## Proposals (the customer can veto at the demo)

- Ten entries (criterion 5), the Recent section's place below the buttons (9), "Clear list" as its words (9), the file's name `recent-documents.toml` (1), nothing in the browser build (13).

## Out of scope

- Recent workspaces (unchanged); pinning entries; a list per workspace; thumbnails in the rows; the OS's own recent-files menu; a "reopen last document at start" option; a separate list for imported SVG or LightBurn files (they are not saved files and are not recorded).

## UX notes

`ux-notes.md`. No new crate, no new dependency, no document or `.curvyo` format change (an app data file only).

## Links

Requirements: R-SYS-014
Code: `curvyo-storage-io/src/recent_documents.rs`, `curvyo-app/src/recent_documents.rs`, `frontend/src/components/panel/RecentDocuments.tsx`
PR: none yet
