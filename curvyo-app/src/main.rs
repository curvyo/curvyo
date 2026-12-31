//! The Curvyo desktop host: a Tauri 2 binary owning native file dialogs,
//! the `.curvyo` file association, the window title and close, and all
//! filesystem access, behind the narrow command/event interface of the
//! `project` module (ADR 0001 §6).
//!
//! `path-node-editing`'s own PR review narrowed this crate's job further:
//! the host does byte I/O only. The actual document lives in the
//! `WasmSession` the frontend owns (`curvyo-editor-wasm`, hosted in the
//! webview); this crate never builds or reads a
//! `curvyo_document_core::Document` itself any more. Save hands this
//! host already-packed bytes and it writes them; Open reads bytes from
//! disk and hands them to the frontend for `WasmSession::open` to parse.

// `CLAUDE.md` §5 allows unwrap/expect in tests; only production code is held
// to the stricter rule.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod cloud_account;
mod cloud_account_commands;
mod cloud_discover;
mod cloud_signin;
mod cloud_signin_listener;
mod cmyk_profile;
mod connector;
mod connector_dial;
mod connector_discover;
mod connector_fire;
mod connector_frame;
mod connector_frame_loop;
mod connector_jog;
mod connector_link;
mod connector_list_edit;
mod connector_local;
mod connector_local_run;
mod connector_local_setup;
mod connector_machine_config;
mod connector_output;
mod connector_own;
mod connector_pairing;
mod connector_plan;
mod connector_point;
mod connector_points;
mod connector_probe;
mod connector_program;
mod connector_restart;
mod connector_rotate;
mod connector_send;
mod connector_service;
mod connector_settings;
mod connector_setup;
mod connector_setup_view;
mod connector_shared;
mod connector_start;
mod connector_token;
mod connector_tool_table;
mod connector_watch;
mod device_keys;
mod devices;
mod dropped_fonts;
mod extensions_file;
mod file_uris;
mod font_documents;
mod font_library;
mod fonts;
mod formats;
mod generator_presets;
#[cfg(target_os = "linux")]
mod import_dialog;
#[cfg(target_os = "linux")]
mod import_preview;
mod job_export;
mod library;
mod library_browse;
mod local_files;
mod machine_profiles;
mod materials;
#[cfg(any(target_os = "macos", test))]
mod menu;
#[cfg(target_os = "linux")]
mod native_file_lists;
mod online;
mod online_fonts;
mod online_state;
mod online_token;
mod palette_files;
mod palettes;
#[cfg(target_os = "linux")]
mod pen_input;
#[cfg(not(target_os = "linux"))]
#[path = "pen_input_none.rs"]
mod pen_input;
mod pen_window;
mod preferences_file;
#[cfg(target_os = "linux")]
mod preview_fonts;
#[cfg(target_os = "linux")]
mod preview_slot;
mod project;
#[cfg(target_os = "linux")]
mod raster;
mod raw_ipc;
mod recent_documents;
mod recovery;
mod recovery_code_file;
mod settings_file;
mod state;
mod stitch_fonts;
mod svg_export;
#[cfg(target_os = "linux")]
mod svg_preview;
mod synced_fonts;
mod tools;
mod window_commands;
mod workspace;
mod workspace_around;
mod workspace_share;
mod workspace_shared;

use std::path::PathBuf;

use tauri::Manager;

use state::AppState;

/// The event the connector watcher emits to the page (`0064`); named here with the other host
/// entry points, which `tests/acceptance_0051_tester.rs` reads for every event the page listens to.
pub(crate) const CONNECTOR_EVENT: &str = "connector-event";

/// Every command the page may invoke (ADR 0001 §6); one line per command, so it is long by design.
#[allow(clippy::too_many_lines)]
fn commands() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        pen_input::pen_watch,
        pen_input::pen_unwatch,
        pen_input::pen_compression,
        pen_window::pen_window_open,
        pen_window::pen_window_close,
        pen_window::bridge_watch,
        pen_window::bridge_send,
        pen_window::pen_window_flags,
        project::take_pending_open,
        project::pick_project,
        project::pick_import_files,
        project::confirm_project_opened,
        project::reset_project,
        project::set_dirty,
        project::set_job_running,
        project::set_shared,
        project::set_view_only,
        project::save_project_bytes,
        project::read_saved_project,
        library::library_scan,
        library::library_rows,
        library::library_page_picture,
        library::library_read_document,
        library::library_add_folder,
        library::library_remove_folder,
        library::library_find_source,
        library::library_open_path,
        library_browse::library_browser_items,
        library_browse::online_icon_tiles,
        online::online_add,
        online::online_add_ready,
        online::online_add_ready_stitch_fonts,
        online::online_installed_set,
        online::online_installed_get,
        online::online_font_picture,
        online::online_font_install,
        online::online_remove,
        online::online_set_token,
        online::online_forget_token,
        online::online_open,
        online::online_add_cancel,
        online::online_search_begin,
        online::online_search_source,
        online::online_thumbnail,
        online::online_icons,
        online::online_load,
        online::online_template_origin,
        online::online_icon_import,
        online::online_open_licence,
        project::quit_app,
        recovery::recovery_list,
        recovery::recovery_begin,
        recovery::recovery_write_asset,
        recovery::recovery_write_copy,
        recovery::recovery_delete_copy,
        recovery::recovery_end,
        recovery::recovery_read_copy,
        recovery::recovery_asset_names,
        recovery::recovery_read_asset,
        recovery::recovery_file_base,
        job_export::pick_job_export_path,
        job_export::write_job_export,
        svg_export::pick_svg_export_path,
        svg_export::write_svg_export,
        formats::read_formats_file,
        formats::write_formats_file,
        formats::set_formats_file_aside,
        formats::import_formats_file,
        formats::export_formats_file,
        settings_file::pick_settings_file,
        settings_file::save_settings_file,
        recovery_code_file::save_recovery_code_file,
        extensions_file::read_extensions_file,
        extensions_file::write_extensions_file,
        preferences_file::read_preferences_file,
        preferences_file::write_preferences_file,
        machine_profiles::list_machine_profiles,
        machine_profiles::write_machine_profile,
        machine_profiles::remove_machine_profile,
        machine_profiles::read_machine_choice,
        machine_profiles::write_machine_choice,
        machine_profiles::read_machines_hidden,
        machine_profiles::write_machines_hidden,
        generator_presets::list_generator_presets,
        generator_presets::write_generator_preset,
        generator_presets::remove_generator_preset,
        cmyk_profile::pick_cmyk_profile_file,
        cmyk_profile::read_picked_cmyk_profile,
        cmyk_profile::read_cmyk_profile_name,
        cmyk_profile::read_cmyk_profile_bytes,
        cmyk_profile::write_cmyk_profile,
        cmyk_profile::forget_cmyk_profile,
        palette_files::pick_palette_file,
        palette_files::export_palette_file,
        palettes::list_palettes,
        palettes::list_legacy_palettes,
        palettes::read_palette_store_marker,
        palettes::write_palette_store_marker,
        palettes::write_palette,
        palettes::remove_palette,
        palettes::read_palette_choice,
        palettes::write_palette_choice,
        palettes::read_colour_history,
        palettes::write_colour_history,
        tools::list_tools,
        tools::write_tool,
        tools::remove_tool,
        materials::list_materials,
        materials::write_material,
        materials::remove_material,
        materials::read_material_order,
        materials::write_material_order,
        materials::read_test_grid_choice,
        materials::write_test_grid_choice,
        materials::read_material_photo,
        materials::write_material_photo,
        materials::remove_material_photo,
        materials::read_retired_test_ids,
        materials::write_retired_test_ids,
        fonts::font_folder_list,
        fonts::system_font_list,
        fonts::font_bytes,
        fonts::pick_font_files,
        fonts::add_font_files,
        dropped_fonts::add_dropped_fonts,
        local_files::read_local_files,
        fonts::remove_font_files,
        synced_fonts::add_synced_fonts,
        synced_fonts::add_synced_stitch_fonts,
        synced_fonts::trash_font_files,
        font_documents::read_font_document,
        font_documents::open_font_document,
        font_library::read_font_library,
        font_library::write_font_library,
        font_library::set_font_library_aside,
        font_library::read_font_checks,
        font_library::write_font_checks,
        connector_pairing::connector_pairing,
        connector_pairing::connector_test,
        connector_pairing::connector_pair,
        connector_pairing::connector_forget,
        connector::connector_send_job,
        connector::connector_command,
        connector_settings::connector_read_settings,
        connector_settings::connector_write_settings,
        connector_frame::connector_send_frame,
        connector_frame_loop::connector_frame_loop_start,
        connector_frame_loop::connector_frame_loop_replace,
        connector_frame_loop::connector_frame_loop_keep,
        connector_frame_loop::connector_frame_loop_end,
        connector_frame_loop::connector_frame_loop_close,
        connector_jog::connector_jog_hold,
        connector_jog::connector_jog_keep,
        connector_jog::connector_jog_release,
        connector_points::connector_points,
        connector_points::connector_path_hold,
        connector_fire::connector_fire_test,
        connector_probe::connector_probe,
        connector::connector_list_command,
        connector_rotate::connector_rotate,
        connector_machine_config::connector_machine_config_command,
        connector_tool_table::connector_tool_table_command,
        connector_output::connector_set_output,
        connector_service::connector_service_command,
        connector_setup::connector_setup_read,
        connector_setup::connector_setup_apply,
        connector_setup::connector_setup_first,
        connector_list_edit::connector_list_edit,
        connector_list_edit::connector_local_list_edit,
        connector_list_edit::connector_devices,
        connector_list_edit::connector_local_devices,
        connector_watch::connector_watch,
        connector_watch::connector_unwatch,
        cloud_discover::cloud_discover_start,
        cloud_discover::cloud_discover_read,
        cloud_discover::cloud_discover_stop,
        cloud_discover::cloud_confirm,
        cloud_account_commands::cloud_me,
        cloud_account_commands::cloud_sign_in_start,
        cloud_account_commands::cloud_sign_in_read,
        cloud_account_commands::cloud_sign_in_cancel,
        cloud_account_commands::cloud_sign_out,
        cloud_account_commands::cloud_account,
        cloud_account_commands::cloud_ticket,
        cloud_account_commands::cloud_sessions,
        cloud_account_commands::cloud_revoke,
        connector_discover::connector_discover_start,
        connector_discover::connector_discover_read,
        connector_discover::connector_discover_stop,
        connector_local::connector_local_settings,
        connector_local::connector_local_other_kind,
        connector_local::connector_local_status,
        connector_local_setup::connector_local_setup_read,
        connector_local_setup::connector_local_setup_apply,
        connector_local::connector_local_start,
        connector_local::connector_local_stop,
        connector_send::connector_send_page_job,
        device_keys::read_device_keys,
        device_keys::write_document_keys,
        devices::read_device_group,
        devices::write_device_group,
        devices::remove_device_group,
        devices::device_host_name,
        devices::prepare_synced_folder,
        devices::pick_synced_folder,
        devices::register_synced_workspace,
        devices::open_synced_workspace,
        devices::create_synced_workspace,
        devices::find_workspace_copy,
        devices::workspace_summary,
        workspace::pick_workspace,
        workspace_around::workspace_folder_for_file,
        workspace_around::make_workspace_for_file,
        workspace::open_recent_workspace,
        workspace::recent_workspaces,
        workspace::remove_recent_workspace,
        recent_documents::recent_documents,
        recent_documents::remove_recent_document,
        recent_documents::clear_recent_documents,
        recent_documents::open_recent_document,
        workspace::close_workspace,
        workspace::scan_open_workspace,
        workspace::apply_workspace_op,
        workspace::read_workspace_document,
        workspace::confirm_workspace_document_opened,
        workspace::probe_workspace_document,
        workspace_share::workspace_marker_share,
        workspace_share::write_workspace_marker_share,
        workspace_share::workspace_marker_ended,
        workspace_share::end_workspace_marker_share,
        workspace_share::write_workspace_id,
        workspace_share::workspace_room_tagged,
        workspace_share::mark_workspace_room_tagged,
        workspace_share::replace_workspace_document,
        workspace_share::write_workspace_index,
        workspace_share::pick_join_folder,
        workspace_share::start_joined_workspace,
        workspace_shared::scan_shared_workspace,
        workspace_shared::keep_workspace_document,
        workspace_shared::restore_workspace_document,
        workspace_shared::read_deleted_document,
        workspace_shared::write_deleted_document,
        workspace_shared::clear_workspace_marker_share,
    ]
}

// invariant: `.build()` only returns an `Err` for a host-level setup
// failure (e.g. the webview engine missing) that leaves the process with
// nothing useful to do; there is no caller to propagate a `Result` to
// from `main`.
#[allow(clippy::expect_used)]
fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(cmyk_profile::PickedProfile::default())
        .manage(connector_local_run::LocalProcess::default())
        .manage(cloud_discover::CloudDiscovery::default())
        .manage(cloud_account::CloudHost::default())
        .manage(connector_discover::Discovery::default())
        .manage(library::LibraryState::default())
        .manage(online::OnlineState::default())
        .manage(workspace_shared::ShareCache::default())
        .manage(device_keys::OpenStore::default())
        .manage(connector::ConnectorState::default())
        .manage(fonts::FontFiles::default())
        .manage(recovery::RecoveryLocks::default())
        .manage(fonts::GrantedFontPaths::default())
        .manage(pen_window::Hub::default())
        // The pen window's page may call its allow-list only (`specs/0158` 2a criterion 21).
        .invoke_handler(window_commands::guarded(commands()))
        // The main window's close button and Alt+F4: a project with unsaved changes holds the
        // close and the page asks; a clean one closes the pen window and then itself. The pen
        // window's close is never held (ADR 0096 A2).
        .on_window_event(|window, event| {
            if window.label() == pen_window::PEN_LABEL {
                pen_window::on_pen_event(window, event);
                return;
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if project::hold_close_for_check(window.app_handle()) {
                    api.prevent_close();
                } else {
                    pen_window::close(window.app_handle());
                }
            }
        })
        .setup(|app| {
            let handle = app.handle().clone();
            online::use_system_key_store(&handle);
            cloud_account_commands::use_system_key_store(&handle);
            online::use_catalogue_record(&handle);
            // WebKitGTK hides a dragged file list from the page; the host keeps it for a drop.
            #[cfg(target_os = "linux")]
            native_file_lists::watch_drags(&handle);
            // The pen's pressure, which WebKitGTK drops, read from GDK (ADR 0094).
            pen_input::manage_sink(&handle);
            if let Some(main) = handle.get_webview_window("main") {
                pen_input::watch_pen(&handle, &main);
            }
            // A font folder an interrupted archive add left is removed at start (`0083`
            // criterion 12).
            if let Ok(dir) = fonts::fonts_dir(&handle) {
                curvyo_storage_io::remove_add_leftovers(&dir);
            }
            // Linux and Windows have no menu bar: Tauri sets no default menu there, and none is
            // built. macOS cannot lose its bar, so it gets the small one of `menu` (criterion 39).
            #[cfg(target_os = "macos")]
            {
                app.set_menu(menu::build(&handle)?)?;
                let menu_handle = handle.clone();
                app.on_menu_event(move |_app, event| {
                    menu::dispatch(&menu_handle, event.id().as_ref());
                });
            }

            // A `.curvyo` opened via the OS file association on Linux/Windows
            // arrives as argv[1] (specs/0001-project-file-foundation, AC5).
            if let Some(path) = std::env::args().nth(1) {
                let path = PathBuf::from(path);
                if path.extension().and_then(|ext| ext.to_str()) == Some(project::PROJECT_EXTENSION)
                {
                    project::open_handed_path(&handle, &path);
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building the Curvyo application");

    app.run(|app_handle, event| {
        // The last window closed or the OS asked to quit: held like the window's close button.
        if let tauri::RunEvent::ExitRequested { api, .. } = &event
            && project::hold_close_for_check(app_handle)
        {
            api.prevent_exit();
        }
        // macOS (and iOS) deliver a double-clicked `.curvyo` as an Apple Event,
        // surfaced here rather than as argv[1] — the file-association half of
        // acceptance criterion 5 that the Linux/Windows argv path above does
        // not cover. Not build-verified on real macOS hardware in this
        // sandbox; code-complete pending that verification.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Opened { urls } = event {
            // One project is open at a time: the first project file of the event is opened and
            // the rest are ignored, so a selection of many files cannot read them all.
            let first = urls.iter().find_map(|url| {
                url.to_file_path().ok().filter(|path| {
                    path.extension().and_then(|ext| ext.to_str())
                        == Some(project::PROJECT_EXTENSION)
                })
            });
            if let Some(path) = first {
                project::open_handed_path(app_handle, &path);
            }
        }
    });
}

#[cfg(test)]
mod capability_tests {
    /// Tauri 2 denies `listen` to a page that has no capability: the host's events (a file the
    /// operating system hands over, a window close with unsaved changes) then never arrive and
    /// the page never says so. The capability file of the main window has to name both calls.
    #[test]
    fn the_main_window_may_listen_to_the_hosts_events() {
        let text = include_str!("../capabilities/default.json");
        let capability: serde_json::Value = serde_json::from_str(text).unwrap();
        let strings = |key: &str| -> Vec<String> {
            capability[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|value| value.as_str().unwrap().to_string())
                .collect()
        };
        assert!(strings("windows").contains(&"main".to_string()));
        let permissions = strings("permissions");
        for needed in ["core:event:allow-listen", "core:event:allow-unlisten"] {
            assert!(permissions.contains(&needed.to_string()), "{needed}");
        }
    }

    /// `specs/0087-image-clipboard-and-drop` criterion 19: the window leaves every drop to the
    /// page, so HTML5 drops with files and image data reach it on Linux, Windows and macOS.
    #[test]
    fn the_main_window_hands_drops_to_the_page() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let window = &config["app"]["windows"][0];
        assert_eq!(window["label"], "main");
        assert_eq!(window["dragDropEnabled"], false);
    }

    /// R-SYS-015 (ADR 7xv5 decision 3, criterion 131): the webview's content security policy
    /// allows a plain `ws:` socket only to `localhost`, `127.0.0.1` and `[::1]`, a second fence
    /// behind the page's one socket helper. A bare `ws:` or `http:` source would let a LAN
    /// address through; the three loopback sources are the constants of the security document.
    #[test]
    fn the_content_security_policy_allows_plain_sockets_to_loopback_only() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        for key in ["csp", "devCsp"] {
            let policy = config["app"]["security"][key].as_str().unwrap();
            let connect = policy
                .split(';')
                .map(str::trim)
                .find_map(|directive| directive.strip_prefix("connect-src "))
                .unwrap();
            let sources: Vec<&str> = connect.split_whitespace().collect();
            for bare in ["ws:", "http:", "*", "ws://*", "ws://*:*"] {
                assert!(!sources.contains(&bare), "{key}: bare {bare}");
            }
            for plain in &sources {
                if plain.starts_with("ws://") || plain.starts_with("http://") {
                    let authority = plain.split("//").nth(1).unwrap();
                    let host = authority
                        .rsplit_once(':')
                        .filter(|(host, port)| {
                            !host.is_empty()
                                && (port.chars().all(|c| c.is_ascii_digit()) || *port == "*")
                                && !host.ends_with(':')
                        })
                        .map_or(authority, |(host, _)| host);
                    assert!(
                        ["localhost", "127.0.0.1", "[::1]", "ipc.localhost"].contains(&host),
                        "{key}: {plain}"
                    );
                }
            }
            for loopback in LOOPBACK_SOURCES {
                assert!(sources.contains(&loopback), "{key}: {loopback}");
            }
            assert!(sources.contains(&"wss:"), "{key}: wss: stays");
        }
    }

    /// The three plain loopback WebSocket sources of the policy (security document Appendix A).
    const LOOPBACK_SOURCES: [&str; 3] = ["ws://localhost:*", "ws://127.0.0.1:*", "ws://[::1]:*"];
}
