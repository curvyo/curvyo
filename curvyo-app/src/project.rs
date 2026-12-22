//! The commands that move a project between the page and the disk: the open and save dialogs, the
//! path and the window title, the dirty flag the host needs for the window close, and quit
//! (`specs/0051-sidebar-and-no-menu/` `adrs.md` decisions 3 and 4). The page owns the document;
//! this module reads and writes bytes and keeps the project's path.
//!
//! Every command that opens a dialog is `async`: `tauri-plugin-dialog`'s `blocking_*` calls must
//! not run on the main thread, and a sync command or a menu callback does.

use std::path::{Path, PathBuf};

use tauri::Wry;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};

use crate::state::{AppState, PendingOpen};

/// The main window's label, matching `tauri.conf.json`.
const MAIN_WINDOW: &str = "main";

/// The native file filter/extension for a Curvyo project, used by both
/// dialogs and the file association in `tauri.conf.json`.
pub(crate) const PROJECT_EXTENSION: &str = "curvyo";
const PROJECT_FILTER_NAME: &str = "Curvyo project";
/// The default filter of Open… (`specs/0024-svg-import-export` UX notes): projects and drawings.
const OPEN_FILTER_NAME: &str = "Curvyo projects and SVG drawings";
const SVG_EXTENSION: &str = "svg";
/// The filter of the Import button (`specs/0058-bitmap-import` criterion 1).
const IMPORT_FILTER_NAME: &str = "Drawings and images";
const IMPORT_EXTENSIONS: [&str; 6] = ["svg", "png", "jpg", "jpeg", "webp", LBRN2_EXTENSION];
/// The `LightBurn` filter of Open… and the Import button (`specs/0179-lbrn2-import` criterion 1,
/// `ux-notes.md` section 1).
const LBRN2_FILTER_NAME: &str = "LightBurn projects";
const LBRN2_EXTENSION: &str = "lbrn2";
/// The second filter of the Import button (`specs/0160-embroidery` criterion 134).
const EMBROIDERY_FILTER_NAME: &str = "Embroidery files";
const EMBROIDERY_EXTENSIONS: [&str; 7] = ["dst", "jef", "exp", "pes", "vp3", "xxx", "u01"];
const DEFAULT_FILE_NAME: &str = "Untitled.curvyo";

/// What the page is told when a file could not be read or written.
const UNREADABLE_FILE: &str = "This file is damaged and can't be read.";
const SAVE_FAILED: &str = "This project couldn't be saved. Check that you have permission to write to this location and that there's enough disk space, then try again.";

/// A host-level failure to even read a path's bytes (missing file,
/// permissions, not a file) — distinct from a `.curvyo` whose *content* is
/// invalid, which is the frontend's own refusal once it tries
/// `WasmSession::open` on bytes this host did successfully read.
#[derive(Clone, serde::Serialize)]
struct OpenErrorPayload {
    message: String,
}

/// What the "open-bytes" event carries: a file the operating system handed to the running app.
#[derive(Clone, serde::Serialize)]
struct OpenBytesPayload {
    path: String,
    bytes: Vec<u8>,
}

/// A project file this host read, or failed to read, as the page receives it: the answer of
/// [`pick_project`] and of [`take_pending_open`]. This host never looks inside the bytes.
#[derive(Clone, serde::Serialize)]
#[serde(tag = "kind")]
pub(crate) enum OpenPayload {
    #[serde(rename = "bytes")]
    Bytes { path: String, bytes: Vec<u8> },
    #[serde(rename = "io_error")]
    IoError { message: String },
}

impl From<PendingOpen> for OpenPayload {
    fn from(pending: PendingOpen) -> Self {
        match pending {
            PendingOpen::Bytes { path, bytes } => Self::Bytes {
                path: path.to_string_lossy().into_owned(),
                bytes,
            },
            PendingOpen::IoError(message) => Self::IoError { message },
        }
    }
}

/// How a save ended, as the page receives it. There is no separate error event.
#[derive(Clone, serde::Serialize)]
#[serde(tag = "kind")]
pub(crate) enum SaveOutcome {
    /// The bytes are written; the project now lives at `path`.
    #[serde(rename = "saved")]
    Saved { file_name: String, path: String },
    /// The maker closed the save dialog; nothing was written.
    #[serde(rename = "cancelled")]
    Cancelled,
    /// The write failed; the project is as it was.
    #[serde(rename = "failed")]
    Failed { message: String },
}

/// The window title for a project: `Curvyo`, `<file> — Curvyo`, and a leading `*` while it has
/// unsaved changes (`specs/0051-sidebar-and-no-menu/` criterion 30). The page applies the same rule
/// to the browser tab's title.
pub(crate) fn window_title(
    file_name: Option<&str>,
    dirty: bool,
    shared: bool,
    view_only: bool,
) -> String {
    let marker = if dirty { "*" } else { "" };
    // A shared document says so (`specs/0092-cooperative-editing` criterion 1d), and so does a
    // view-only one (ADR dqvc decision 3).
    let shared = format!(
        "{}{}",
        if shared { " (shared)" } else { "" },
        if view_only { " (view only)" } else { "" }
    );
    match (file_name, ()) {
        (Some(name), ()) => format!("{marker}{name}{shared} — Curvyo"),
        (None, ()) if shared.is_empty() => format!("{marker}Curvyo"),
        (None, ()) => format!("{marker}Untitled{shared} — Curvyo"),
    }
}

/// The name the title gives the open project: "Box job / Sides / Lid" for a document inside the
/// open workspace (`specs/0095-workspace` criterion 11), otherwise its file name.
pub(crate) fn title_name(workspace: Option<&Path>, path: Option<&Path>) -> Option<String> {
    let path = path?;
    let inside =
        workspace.and_then(|root| Some((root.file_name()?, path.strip_prefix(root).ok()?)));
    let Some((root_name, rest)) = inside else {
        return path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned());
    };
    let mut parts = vec![root_name.to_string_lossy().into_owned()];
    parts.extend(
        rest.components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    if let Some(last) = parts.last_mut()
        && let Some(stem) = Path::new(last.as_str())
            .file_stem()
            .filter(|_| last.to_lowercase().ends_with(".curvyo"))
    {
        *last = stem.to_string_lossy().into_owned();
    }
    Some(parts.join(" / "))
}

/// The name the title gives the open project: its place in the workspace when it was opened from
/// the workspace's tree, otherwise its file name, even inside the workspace's folder
/// (`specs/0095-workspace` criterion 3).
pub(crate) fn project_title_name(state: &AppState) -> Option<String> {
    let (path, in_workspace) = {
        let project = state.lock_project();
        (project.path.clone(), project.in_workspace)
    };
    let workspace = state.workspace().filter(|_| in_workspace);
    title_name(workspace.as_deref(), path.as_deref())
}

/// Puts the project's file name and dirty state into the window title.
pub(crate) fn refresh_window_title(app: &AppHandle) {
    let state = app.state::<AppState>();
    let file_name = project_title_name(&state);
    let title = window_title(
        file_name.as_deref(),
        state.is_dirty(),
        state.is_shared(),
        state.is_view_only(),
    );
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        let _ = window.set_title(&title);
    }
    if let Some(pen) = app.get_webview_window(crate::pen_window::PEN_LABEL) {
        let _ = pen.set_title(&crate::pen_window::pen_title(app));
    }
}

/// Returns and clears any open payload buffered before the frontend had
/// mounted — the file-association launch path's open attempt runs in
/// `.setup()`, ahead of any `listen()` call. Call once, at mount.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn take_pending_open(state: tauri::State<AppState>) -> Option<OpenPayload> {
    state.take_pending_open().map(OpenPayload::from)
}

/// Shows the native open dialog and reads the chosen file. `None` when the maker cancelled. The
/// answer returns to the caller, not as an event, so a file chosen after "Discard" never raises a
/// second unsaved-changes check (`specs/0051-sidebar-and-no-menu/` criterion 18). Nothing about
/// the open project changes here: [`confirm_project_opened`] does that once the page has parsed
/// the bytes.
///
/// `kind` chooses the filters: `"open"` and `"template"` (`specs/0046-document-shapes` criterion
/// 19, stage 2) list projects and SVG drawings, then all files (`specs/0024-svg-import-export`
/// criterion 1); anything else projects only. The page decides by the content what the file is.
#[tauri::command]
#[allow(clippy::unused_async)] // async keeps the blocking dialog off the main thread
pub(crate) async fn pick_project(app: AppHandle, kind: Option<String>) -> Option<OpenPayload> {
    let dialog = match kind.as_deref() {
        Some("template") => parented(
            &app,
            app.dialog()
                .file()
                .add_filter(OPEN_FILTER_NAME, &[PROJECT_EXTENSION, SVG_EXTENSION])
                .add_filter("All files", &["*"]),
        ),
        Some("open") => parented(
            &app,
            app.dialog()
                .file()
                .add_filter(OPEN_FILTER_NAME, &[PROJECT_EXTENSION, SVG_EXTENSION])
                .add_filter(LBRN2_FILTER_NAME, &[LBRN2_EXTENSION])
                .add_filter("All files", &["*"]),
        ),
        _ => project_dialog(&app),
    };
    let picked = dialog.blocking_pick_file()?;
    let path = picked.into_path().ok()?;
    Some(read_project(&path).into())
}

/// The Import button's dialog (`specs/0058-bitmap-import` criteria 1 and 5): drawings and
/// images, then all files, several at once; each chosen file read, in the order the dialog
/// returns them. Empty when the maker cancelled. The page decides by the content what each is.
#[tauri::command]
#[allow(clippy::unused_async)] // async keeps the blocking dialog off the main thread
pub(crate) async fn pick_import_files(app: AppHandle) -> Vec<OpenPayload> {
    pick_import_paths(&app)
        .into_iter()
        .map(|path| read_project(&path).into())
        .collect()
}

/// Linux: our GTK3 dialog with the preview pane of the selected image (`specs/0087-image-clipboard-and-drop`
/// criterion 26, `adrs.md` decision 6).
#[cfg(target_os = "linux")]
fn pick_import_paths(app: &AppHandle) -> Vec<PathBuf> {
    crate::import_dialog::pick_files(
        app,
        &[
            (IMPORT_FILTER_NAME, &IMPORT_EXTENSIONS),
            (EMBROIDERY_FILTER_NAME, &EMBROIDERY_EXTENSIONS),
            (LBRN2_FILTER_NAME, &[LBRN2_EXTENSION]),
            ("All files", &["*"]),
        ],
    )
}

/// Windows and macOS: the OS dialog with its own preview (the recorded deviation of
/// `specs/0087-image-clipboard-and-drop` `adrs.md` decision 6).
#[cfg(not(target_os = "linux"))]
fn pick_import_paths(app: &AppHandle) -> Vec<PathBuf> {
    parented(
        app,
        app.dialog()
            .file()
            .add_filter(IMPORT_FILTER_NAME, &IMPORT_EXTENSIONS)
            .add_filter(EMBROIDERY_FILTER_NAME, &EMBROIDERY_EXTENSIONS)
            .add_filter(LBRN2_FILTER_NAME, &[LBRN2_EXTENSION])
            .add_filter("All files", &["*"]),
    )
    .blocking_pick_files()
    .unwrap_or_default()
    .into_iter()
    .filter_map(|picked| picked.into_path().ok())
    .collect()
}

/// The frontend's confirmation that bytes this host handed it (via
/// "open-bytes", [`pick_project`] or [`take_pending_open`]) parsed successfully and are now
/// the live `WasmSession`. Only now does this host start treating `path`
/// as the open project's own path — acceptance criterion 7: a refusal
/// (the frontend never calling this) must never touch an already-open
/// project, and nothing here ever does. The opened project is clean.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn confirm_project_opened(app: AppHandle, path: String) {
    crate::recent_documents::record(&app, Path::new(&path));
    app.state::<AppState>().confirm_opened(PathBuf::from(path));
    refresh_window_title(&app);
}

/// New, Close, and the start of every page (a reload included): the page holds an empty,
/// never-saved, clean project, so the host forgets the path and the dirty flag of whatever was
/// open before. A file handed over at launch stays buffered.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn reset_project(app: AppHandle) {
    app.state::<AppState>().reset_project();
    refresh_window_title(&app);
}

/// The page's report that the project has, or no longer has, unsaved changes. The host needs it
/// for the window close, which it decides without asking the page (criterion 41).
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn set_dirty(app: AppHandle, dirty: bool) {
    app.state::<AppState>().set_dirty(dirty);
    refresh_window_title(&app);
}

/// The page's report that a job runs, or no longer runs, on the connector of this computer.
/// The window close then waits for the page's check (`specs/0169` criterion 4).
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn set_job_running(app: AppHandle, running: bool) {
    app.state::<AppState>().set_job_running(running);
}

/// The page reports whether the open document is shared: the title says "(shared)".
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn set_shared(app: AppHandle, shared: bool) {
    app.state::<AppState>().set_shared(shared);
    refresh_window_title(&app);
}

/// The page reports whether the open document is view only: the title says "(view only)".
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn set_view_only(app: AppHandle, view_only: bool) {
    app.state::<AppState>().set_view_only(view_only);
    refresh_window_title(&app);
}

/// The frontend's half of Save/Save As: here are the live session's
/// already-packed bytes, write them. `save_as` forces the native save
/// dialog even when a path is already known (acceptance criterion 3);
/// otherwise an unknown path falls back to the same dialog (first-ever
/// save). The page joined `thumbnail.png` and the page pictures into the bytes in one pass
/// (`specs/0095-workspace` criterion 6, `specs/0137` criterion 2); the host writes them as given.
#[tauri::command]
#[allow(clippy::unused_async)] // async keeps the blocking dialog off the main thread
pub(crate) async fn save_project_bytes(
    app: AppHandle,
    bytes: Vec<u8>,
    save_as: bool,
    suggested_name: Option<String>,
) -> SaveOutcome {
    let state = app.state::<AppState>();
    let (known_path, known_name) = {
        let project = state.lock_project();
        (project.path.clone(), project.file_name())
    };
    // A project opened from an SVG has no file yet; the dialog offers the SVG's name with
    // `.curvyo` (`specs/0024-svg-import-export` criterion 2).
    let known_name = known_name.or(suggested_name);
    let path = if save_as { None } else { known_path };
    let Some(path) = path.or_else(|| pick_save_path(&app, known_name.as_deref())) else {
        return SaveOutcome::Cancelled;
    };

    if curvyo_storage_io::write_atomic(&path, &bytes).is_err() {
        // A failed save that looks successful is the worst failure mode
        // this product can have — report it, don't just return.
        return SaveOutcome::Failed {
            message: SAVE_FAILED.to_string(),
        };
    }

    let mut project = state.lock_project();
    project.path = Some(path.clone());
    let file_name = project
        .file_name()
        .unwrap_or_else(|| DEFAULT_FILE_NAME.to_string());
    drop(project);
    crate::recent_documents::record(&app, &path);
    refresh_window_title(&app);
    SaveOutcome::Saved {
        file_name,
        path: path.to_string_lossy().into_owned(),
    }
}

/// The file a Save replaces, refused when the project has no path or no file there: the page joins
/// what a workspace's background writer wrote into it before it packs the document
/// (`specs/yccg-cloud` c1 fix round 12, N47).
#[tauri::command]
#[allow(clippy::unused_async)] // async keeps the read off the main thread
pub(crate) async fn read_saved_project(app: AppHandle) -> Result<tauri::ipc::Response, String> {
    let path = app.state::<AppState>().lock_project().path.clone();
    path.and_then(|path| curvyo_storage_io::read_to_vec(&path).ok())
        .map(tauri::ipc::Response::new)
        .ok_or_else(|| "not-found".to_owned())
}

/// Leaves the application: the page asked, after Discard, a successful Save, or with nothing to
/// lose. The exit is not held.
#[tauri::command]
#[allow(clippy::needless_pass_by_value)]
pub(crate) fn quit_app(app: AppHandle) {
    app.state::<AppState>().begin_quit();
    app.exit(0);
}

/// Tells the page that the window is being closed while the project has unsaved changes; it shows
/// the check and ends with [`quit_app`]. Returns whether the close was held.
pub(crate) fn hold_close_for_check(app: &AppHandle) -> bool {
    if !app.state::<AppState>().must_hold_close() {
        return false;
    }
    let _ = app.emit("close-requested", ());
    true
}

/// Quit from the application menu of macOS: leaves at once when there is nothing to lose, otherwise
/// asks the page, which ends with [`quit_app`] after Discard or a successful Save.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn request_quit(app: &AppHandle) {
    if !hold_close_for_check(app) {
        app.exit(0);
    }
}

/// Reads the bytes at `path`, or says why that failed.
fn read_project(path: &Path) -> PendingOpen {
    match curvyo_storage_io::read_to_vec(path) {
        Ok(bytes) => PendingOpen::Bytes {
            path: path.to_path_buf(),
            bytes,
        },
        // Not one of curvyo_document_core::OpenError's three cases (that
        // taxonomy is about file *content*, and only the frontend's
        // `WasmSession::open` ever sees it now), but the UI has one
        // failure dialog, so an unreadable path is reported the same way
        // a damaged container used to be.
        Err(_) => PendingOpen::IoError(UNREADABLE_FILE.to_string()),
    }
}

/// A file the operating system handed to the app (the file association at launch, or macOS's
/// Apple Event while it runs): reads it and tells the page by event, and by the buffer for a page
/// that has not mounted yet (acceptance criterion 7: a refusal never touches an already-open
/// project; [`confirm_project_opened`] does that once the page has parsed the bytes).
pub(crate) fn open_handed_path(app: &AppHandle, path: &Path) {
    let pending = read_project(path);
    match &pending {
        PendingOpen::Bytes { path, bytes } => {
            let _ = app.emit(
                "open-bytes",
                OpenBytesPayload {
                    path: path.to_string_lossy().into_owned(),
                    bytes: bytes.clone(),
                },
            );
        }
        PendingOpen::IoError(message) => {
            let _ = app.emit(
                "open-error",
                OpenErrorPayload {
                    message: message.clone(),
                },
            );
        }
    }
    app.state::<AppState>().set_pending_open(pending);
}

/// A file dialog for project files, modal to the main window: on Linux and Windows the window
/// stays operable while a dialog without a parent is up, and a New or Discard pressed meanwhile
/// would make the dialog's answer land on a different project.
fn project_dialog(app: &AppHandle) -> FileDialogBuilder<Wry> {
    parented(
        app,
        app.dialog()
            .file()
            .add_filter(PROJECT_FILTER_NAME, &[PROJECT_EXTENSION]),
    )
}

/// `dialog` modal to the main window, when it exists.
pub(crate) fn parented(app: &AppHandle, dialog: FileDialogBuilder<Wry>) -> FileDialogBuilder<Wry> {
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

/// The native Save As… dialog, defaulting to the project's file name, or `Untitled.curvyo`.
fn pick_save_path(app: &AppHandle, current_name: Option<&str>) -> Option<PathBuf> {
    project_dialog(app)
        .set_file_name(current_name.unwrap_or(DEFAULT_FILE_NAME))
        .blocking_save_file()
        .and_then(|file_path| file_path.into_path().ok())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{project_title_name, title_name, window_title};
    use crate::state::AppState;

    /// `specs/0095-workspace` criterion 11: a workspace document is titled by the workspace's name
    /// and its path inside it; any other file by its file name.
    #[test]
    fn a_workspace_document_is_titled_by_its_place_in_the_workspace() {
        let root = Path::new("/home/maker/Box job");
        assert_eq!(
            title_name(Some(root), Some(&root.join("Sides/Lid.curvyo"))).as_deref(),
            Some("Box job / Sides / Lid")
        );
        assert_eq!(
            title_name(Some(root), Some(Path::new("/tmp/Poster.curvyo"))).as_deref(),
            Some("Poster.curvyo")
        );
        assert_eq!(
            title_name(None, Some(&root.join("Lid.curvyo"))).as_deref(),
            Some("Lid.curvyo")
        );
        assert_eq!(title_name(Some(root), None), None);
    }

    /// `specs/0095-workspace` criterion 3: a file opened with plain Open keeps today's title even
    /// when it lies inside the open workspace; one opened from the tree is titled by its place.
    #[test]
    fn a_file_opened_with_open_keeps_its_file_name_title_inside_the_workspace() {
        let root = Path::new("/home/maker/Box job");
        let state = AppState::default();
        state.set_workspace(Some(root.to_path_buf()));
        state.confirm_opened(root.join("Sides/Lid.curvyo"));
        assert_eq!(project_title_name(&state).as_deref(), Some("Lid.curvyo"));
        state.confirm_workspace_opened(root.join("Sides/Lid.curvyo"));
        assert_eq!(
            project_title_name(&state).as_deref(),
            Some("Box job / Sides / Lid")
        );
        state.follow_move(&root.join("Sides"), &root.join("Walls"));
        assert_eq!(
            project_title_name(&state).as_deref(),
            Some("Box job / Walls / Lid")
        );
        state.confirm_opened(root.join("Walls/Lid.curvyo"));
        assert_eq!(project_title_name(&state).as_deref(), Some("Lid.curvyo"));
    }

    /// Criterion 30: the title for every combination of file name and dirty state.
    #[test]
    fn the_title_names_the_file_and_marks_unsaved_changes() {
        assert_eq!(window_title(None, false, false, false), "Curvyo");
        assert_eq!(window_title(None, true, false, false), "*Curvyo");
        assert_eq!(
            window_title(Some("Poster.curvyo"), false, false, false),
            "Poster.curvyo — Curvyo"
        );
        assert_eq!(
            window_title(Some("Poster.curvyo"), true, false, false),
            "*Poster.curvyo — Curvyo"
        );
    }

    /// ADR dqvc decision 3: a view-only document is marked in the title.
    #[test]
    fn a_view_only_document_is_marked_in_the_title() {
        assert_eq!(
            window_title(Some("Poster.curvyo"), false, false, true),
            "Poster.curvyo (view only) — Curvyo"
        );
        assert_eq!(
            window_title(None, false, false, true),
            "Untitled (view only) — Curvyo"
        );
    }

    /// `specs/0092-cooperative-editing` criterion 1d: a shared document is marked in the title.
    #[test]
    fn a_shared_document_is_marked_in_the_title() {
        assert_eq!(
            window_title(Some("Poster.curvyo"), true, true, false),
            "*Poster.curvyo (shared) — Curvyo"
        );
        assert_eq!(
            window_title(None, true, true, false),
            "*Untitled (shared) — Curvyo"
        );
    }
}
