# Plan: recent documents

Crates: `curvyo-storage-io` (list rules and file text), `curvyo-app` (commands, hooks into open and save), frontend (hook, section, pure words). No new crate, no new dependency.

## Tasks
- [x] `curvyo-storage-io/src/recent_documents.rs` with `tests/recent_documents_39n4.rs` and the golden `tests/fixtures/recent-documents_v1.toml`: order, dedupe by canonical path, cap 10, remove, clear, missing flag, newer and damaged text - criteria 1, 4 to 8
- [x] `curvyo-app/src/recent_documents.rs`: `recent_documents`, `remove_recent_document`, `clear_recent_documents`, `open_recent_document` (through `open_handed_path`, so the unsaved check runs); recorded in `confirm_project_opened`, `save_project_bytes` and `confirm_workspace_document_opened`; test for newer and damaged files - criteria 2, 3, 8, 11, 12, 14
- [x] Frontend: `lib/recentDocuments.ts` + `tests/recentDocuments.test.ts` (row words), `hooks/useRecentDocuments.ts`, `components/panel/RecentDocuments.tsx`, `FileTab` prop `recent`, browser stubs in `platform/host.ts` - criteria 9, 10, 11, 13
- [x] `docs/requirements.md` R-SYS-014, `specs/README.md` row

## Validation
`cargo nextest run --workspace -E 'package(curvyo-storage-io)'`, the same for `curvyo-app`, `npm test`, then the full gate of `CLAUDE.md` §7. Pressing a row in the running app (the unsaved check, the missing row) is for the demo.
