// The one place the frontend talks to its host. Inside the Tauri desktop
// shell `invoke`/`listen` are Tauri's own, unchanged. In a plain browser (the
// public demo build, docs/deploy-demo.md) there is no host: the same two
// functions are served by a tiny in-page implementation, so `App` runs
// the same code on both. Browser Open reads a picked file, Save downloads it
// and counts as saved: the page cannot see whether the browser's own save prompt was cancelled.
import { addSyncedStitchFonts } from "@/lib/browserStitchFonts";
import {
  readStoredProfileBytes,
  readStoredProfileName,
  removeStoredProfile,
  writeStoredProfile,
} from "@/platform/cmykProfileStore";
import { Channel, invoke as tauriInvoke } from "@tauri-apps/api/core";
import {
  listen as tauriListen,
  type EventCallback,
  type UnlistenFn,
} from "@tauri-apps/api/event";

import {
  browserDocumentBytes,
  browserFontBytes,
  listBrowserFonts,
  removeBrowserFontFiles,
} from "@/lib/browserFonts";
import { ARGS_HEADER, asciiJson } from "@/lib/binaryArgs";
import { addBrowserSyncedFonts } from "@/lib/browserSyncedFonts";
import { withMachine } from "@/lib/connectorMachine";
import { browserDeviceName } from "@/lib/browserDevice";
import { browserKeyStore, readDeviceKeys, writeRoomKeys } from "@/lib/deviceKeyStore";
import { recordTextRefusal } from "@/lib/materialHostWrites";
import { browserPhotoCommands, indexedDbPhotoStore } from "@/lib/materialPhotoStore";
import { browserWorkspaceCommands, forgetOpenDocument, readOpenDocument, saveOpenDocument } from "@/platform/browserWorkspaces";
import { detectPlatform, type PlatformKind } from "@/lib/platformKind";
import type { OpenPayload, SaveOutcome } from "@/lib/projectState";
import { NOT_AVAILABLE_IN_THIS_WINDOW, roleOf, windowAllows, type WindowRole } from "@/lib/windowRole";

export { NOT_AVAILABLE_IN_THIS_WINDOW, type WindowRole };

/** True inside the Tauri desktop shell, false in a plain browser. */
export const isTauri = "__TAURI_INTERNALS__" in window;

/** This page's role. */
export const WINDOW_ROLE: WindowRole = roleOf(window.location?.search ?? "", isTauri);

/** The build and system the page runs on: which file chords exist and how they are named. */
export const PLATFORM: PlatformKind = detectPlatform(navigator.platform, isTauri);

/** The name a download gets when the project has none. */
const DEFAULT_FILE_NAME = "Untitled.curvyo";

/** Browser Save: downloads the bytes as `fileName`. */
function download(bytes: number[], fileName: string): SaveOutcome {
  const url = URL.createObjectURL(new Blob([new Uint8Array(bytes)]));
  const link = document.createElement("a");
  link.href = url;
  link.download = fileName;
  link.click();
  URL.revokeObjectURL(url);
  return { kind: "saved", file_name: fileName, path: fileName };
}

/** What the browser's picker offers per dialog kind (`specs/0024-svg-import-export` criterion 1):
 * Open… and Template projects and SVG drawings (`specs/0046-document-shapes` stage 2). */
const PICKER_ACCEPT: Record<string, string> = {
  open: ".curvyo,.svg,image/svg+xml,.lbrn2",
  template: ".curvyo,.svg,image/svg+xml",
  project: ".curvyo",
};

/** What the Import button's picker offers (`specs/0058-bitmap-import` criterion 1): drawings and
 * images, embroidery files (`specs/0160-embroidery` criterion 134) and LightBurn projects
 * (`specs/0179-lbrn2-import` criterion 1). */
const IMPORT_ACCEPT =
  ".svg,.png,.jpg,.jpeg,.webp,image/svg+xml,image/png,image/jpeg,image/webp," +
  ".dst,.jef,.exp,.pes,.vp3,.xxx,.u01,.lbrn2";

/** Browser Import: every picked file's name and bytes in the picker's order, none when the
 * picker was cancelled; a file that cannot be read is its read error. */
function pickImportFiles(): Promise<OpenPayload[]> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.multiple = true;
    input.accept = IMPORT_ACCEPT;
    input.onchange = () => {
      const files = Array.from(input.files ?? []);
      void Promise.all(
        files.map((file) =>
          file.arrayBuffer().then(
            (buffer): OpenPayload => ({
              kind: "bytes",
              path: file.name,
              bytes: Array.from(new Uint8Array(buffer)),
            }),
            (): OpenPayload => ({ kind: "io_error", message: "This file couldn't be read." }),
          ),
        ),
      ).then(resolve);
    };
    input.addEventListener("cancel", () => resolve([]));
    window.addEventListener(
      "focus",
      () => window.setTimeout(() => (input.files?.length ? undefined : resolve([])), 1500),
      { once: true },
    );
    input.click();
  });
}

/** Browser Open: the picked file's name and bytes, `null` when the picker was cancelled, or the
 * read error. The answer returns to the caller, as the desktop command's does. */
function pickProject(kind: string): Promise<OpenPayload | null> {
  return new Promise((resolve) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = PICKER_ACCEPT[kind] ?? PICKER_ACCEPT.project;
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) {
        resolve(null);
        return;
      }
      file.arrayBuffer().then(
        (buffer) =>
          resolve({ kind: "bytes", path: file.name, bytes: Array.from(new Uint8Array(buffer)) }),
        () => resolve({ kind: "io_error", message: "This file couldn't be read." }),
      );
    };
    input.addEventListener("cancel", () => resolve(null));
    // An engine that sends no `cancel` would leave this open for good, and the dialog gate with
    // it. When the window gets the focus back and no file arrived, the picker was dismissed.
    window.addEventListener(
      "focus",
      () => window.setTimeout(() => (input.files?.length ? undefined : resolve(null)), 1500),
      { once: true },
    );
    input.click();
  });
}

/** Where the browser build keeps the text of the formats file
 * (`specs/0045-document-formats-library/` criterion 31). Every access is
 * guarded: a failure means the built-in formats only. */
const FORMATS_KEY = "curvyo.document-formats";
/** The browser keeps `extensions.toml` here (ADR 0034 §6). */
const EXTENSIONS_KEY = "curvyo.extensions";
/** The browser keeps `preferences.toml` here (`specs/0175-editing-basics` criterion 19). */
const PREFERENCES_KEY = "curvyo.preferences";
/** The machine profile records, one entry per profile (`curvyo.machines/<id>`), and the last
 * pick of this browser (ADR 0038 §1, §6). */
export const MACHINES_PREFIX = "curvyo.machines/";
const MACHINE_CHOICE_KEY = "curvyo.machine-choice";
/** The deleted built-in machines of this browser (ADR 0101 decision 2). */
const MACHINES_HIDDEN_KEY = "curvyo.machines-hidden";
/** The material records, one entry per material (`curvyo.materials/<id>`), their list order and
 * the remembered test grid values of this browser (ADR 0055 §1, §5, §6). */
const MATERIALS_PREFIX = "curvyo.materials/";
const MATERIAL_ORDER_KEY = "curvyo.material-order";
/** The generator preset records, one entry per preset (`curvyo.generator-presets/<id>`, ADR 0105
 * decision 1); never part of a document. */
export const GENERATOR_PRESETS_PREFIX = "curvyo.generator-presets/";
/** The CNC tool records, one entry per tool (`curvyo.tools/<id>`, `specs/0161` `adrs.md` CN23). */
export const TOOLS_PREFIX = "curvyo.tools/";
/** The colour palette records, one entry per palette (`curvyo.palettes/<id>`, ADR 54aq decision 1);
 * never part of a document. A damaged entry stays byte for byte (no `.broken` key). */
export const LEGACY_PALETTES_PREFIX = "curvyo.palettes/";
/** The palette store files, one entry per palette holding its `.gpl` text (`curvyo.palettes-gpl/<id>`,
 * ADR 1v1w decision 6), and the marker that says the format 1 entries were migrated. */
export const PALETTES_PREFIX = "curvyo.palettes-gpl/";
const PALETTES_MARKER_KEY = "curvyo.palettes-store";
/** The active palette and the colour history of this browser (ADR 54aq decisions 7 and 8). */
const PALETTE_CHOICE_KEY = "curvyo.palette-choice";
const COLOUR_HISTORY_KEY = "curvyo.colour-history";
const TEST_GRID_CHOICE_KEY = "curvyo.test-grid-choice";
/** The test ids never given again (ADR 0058 §1, §4); the photos are in IndexedDB
 * (`materialPhotoStore`), `localStorage` cannot hold them. */
const RETIRED_TEST_IDS_KEY = "curvyo.retired-test-ids";
/** The browser's material photo commands over IndexedDB. */
const browserPhotos = browserPhotoCommands(indexedDbPhotoStore);
/** The font library's text and the check cache in the browser build (`0075` decisions 1, 5). */
const FONT_LIBRARY_KEY = "curvyo.font-library";
const FONT_CHECKS_KEY = "curvyo.font-checks";

/** Every stored record under `prefix` (machine profiles, materials) as `{ name: "<id>.json",
 * text }`; other keys are ignored. */
function listBrowserRecords(prefix: string, extension = "json"): { name: string; text: string }[] {
  const records: { name: string; text: string }[] = [];
  for (let index = 0; index < window.localStorage.length; index += 1) {
    const key = window.localStorage.key(index);
    if (key?.startsWith(prefix)) {
      records.push({ name: `${key.slice(prefix.length)}.${extension}`, text: readStored(key) ?? "" });
    }
  }
  return records;
}

function readStored(key: string): string | null {
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Browser Import: a picked `.toml` file's name and text, or `null` when the
 * picker was cancelled. */
function pickTextFile(accept = ".toml"): Promise<{ name: string; text: string } | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = accept;
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) {
        resolve(null);
        return;
      }
      file.text().then((text) => resolve({ name: file.name, text }), reject);
    };
    input.addEventListener("cancel", () => resolve(null));
    input.click();
  });
}

/** Browser Import palette… (`specs/0022-color-management` criteria 24, 25, 33, ADR 54aq decision 17):
 * the picked file's name and at most `limit + 1` of its bytes, read in the page and uploaded
 * nowhere; `null` when the picker was cancelled; a rejection says why the file was not read. */
/** The file Load CMYK profile… picked, until its bytes are read. */
let pickedProfile: Uint8Array | null = null;

function pickPaletteFile(limit: number, accept = ".gpl"): Promise<{ name: string; bytes: number[] } | null> {
  return new Promise((resolve, reject) => {
    const input = document.createElement("input");
    input.type = "file";
    // A hint only: whether every browser still offers other files is a demo check.
    input.accept = accept;
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) {
        resolve(null);
        return;
      }
      file.slice(0, limit + 1).arrayBuffer().then(
        (buffer) => resolve({ name: file.name, bytes: Array.from(new Uint8Array(buffer)) }),
        () => reject(new Error("the file could not be read")),
      );
    };
    input.addEventListener("cancel", () => resolve(null));
    // An engine that sends no `cancel`: the focus coming back with no file means it was dismissed.
    window.addEventListener(
      "focus",
      () => window.setTimeout(() => (input.files?.length ? undefined : resolve(null)), 1500),
      { once: true },
    );
    input.click();
  });
}

/** Browser Export SVG… (`specs/0024-svg-import-export` criterion 4): one Blob, downloaded as
 * `name`. */
/** Drops a room's keys from this browser's key store (a New workspace cancelled, a held room
 * deleted): browser-only, so not a host command. */
export function removeBrowserRoomKeys(room: string): Promise<void> {
  return isTauri ? Promise.resolve() : Promise.resolve(browserKeyStore.remove(`room:${room}`)).then(() => undefined);
}

/** "Download a copy" of an open cloud document, a browser-only action (the desktop's file is on
 * disk): the current content as a file, the open document and its dirty state untouched
 * (`specs/yccg-cloud` c1 criterion 51). Not a host command, as `downloadSvg`. */
export function downloadCopy(bytes: Uint8Array, fileName: string): void {
  download(Array.from(bytes), fileName || DEFAULT_FILE_NAME);
}

export function downloadSvg(name: string, text: string): void {
  const url = URL.createObjectURL(new Blob([text], { type: "image/svg+xml" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

function downloadText(name: string, text: string) {
  const url = URL.createObjectURL(new Blob([text], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

/** The browser has no machine connector client: only the desktop app talks to one. */
function notInTheBrowser(command: string): never {
  throw new Error(`${command} needs the desktop app`);
}

const browserCommands: Record<string, (args?: Record<string, unknown>) => unknown> = {
  take_pending_open: () => null,
  // The native pen reader exists in the desktop app only (ADR 0094): the probe says so.
  pen_watch: () => false,
  pen_unwatch: () => undefined,
  pen_compression: () => undefined,
  // No pen window in the browser build (`specs/0158-pen-display` slice 2a criterion 1): the
  // route answers "not available" without an error.
  pen_window_open: () => {
    throw NOT_AVAILABLE_IN_THIS_WINDOW;
  },
  pen_window_close: () => undefined,
  pen_window_flags: () => undefined,
  bridge_watch: () => {
    throw NOT_AVAILABLE_IN_THIS_WINDOW;
  },
  bridge_send: () => undefined,
  pick_project: (args) => {
    forgetOpenDocument();
    return pickProject(String(args?.kind ?? "project"));
  },
  pick_import_files: () => pickImportFiles(),
  confirm_project_opened: () => undefined,
  reset_project: () => forgetOpenDocument(),
  set_dirty: () => undefined,
  set_job_running: () => undefined,
  // The browser downloads an export without a dialog (`specs/0024-svg-import-export` criterion 4);
  // the page calls these two only on the desktop.
  pick_svg_export_path: (args) => String(args?.suggestedName ?? "Untitled.svg"),
  write_svg_export: () => {
    throw new Error("the browser downloads an SVG export");
  },
  // The browser downloads a job file without a dialog (`specs/0029` criterion 27); the page calls
  // these two only on the desktop.
  pick_job_export_path: (args) => String(args?.suggestedName ?? "Untitled.gcode"),
  write_job_export: () => {
    throw new Error("the browser downloads a job file");
  },
  // A workspace document open from this browser's storage is saved there; anything else downloads.
  save_project_bytes: async (args) => {
    const bytes = args?.bytes as number[];
    const stored = args?.saveAs ? null : await saveOpenDocument(Uint8Array.from(bytes));
    if (stored) {
      return stored;
    }
    forgetOpenDocument();
    return download(bytes, String(args?.fileName ?? DEFAULT_FILE_NAME));
  },
  read_saved_project: async () => (await readOpenDocument()) ?? Promise.reject("not-found"),
  read_formats_file: () => readStored(FORMATS_KEY),
  write_formats_file: (args) => window.localStorage.setItem(FORMATS_KEY, String(args?.text)),
  set_formats_file_aside: () => {
    const text = readStored(FORMATS_KEY);
    if (text !== null) {
      window.localStorage.setItem(`${FORMATS_KEY}.broken`, text);
    }
    window.localStorage.removeItem(FORMATS_KEY);
  },
  import_formats_file: () => pickTextFile(),
  // The Machine pane's Load and Save work in the browser too (`specs/3q0n` UX 1.2).
  pick_settings_file: () => pickTextFile(".txt,.gcode,.nc"),
  save_settings_file: (args) => {
    downloadText(String(args?.suggestedName ?? "settings.txt"), String(args?.text));
    return true;
  },
  read_extensions_file: () => readStored(EXTENSIONS_KEY),
  write_extensions_file: (args) => window.localStorage.setItem(EXTENSIONS_KEY, String(args?.text)),
  read_preferences_file: () => readStored(PREFERENCES_KEY),
  write_preferences_file: (args) => window.localStorage.setItem(PREFERENCES_KEY, String(args?.text)),
  // The connector row says "Needs the desktop app" in the browser and never calls these
  // (`specs/0064-machine-connector`, UX notes §9).
  // The recovery copies live in this browser's IndexedDB (`recoveryStore`'s browser store), never
  // through these desktop commands (`specs/0136-autosave-and-restore`).
  // The browser's library runs its own index over the stored workspaces (`libraryApi`, ADR 0084
  // decision 10); it has no added folders and opens no file of the disk.
  library_scan: () => notInTheBrowser("library_scan"),
  library_rows: () => notInTheBrowser("library_rows"),
  library_page_picture: () => notInTheBrowser("library_page_picture"),
  library_read_document: () => notInTheBrowser("library_read_document"),
  library_find_source: () => notInTheBrowser("library_find_source"),
  library_add_folder: () => notInTheBrowser("library_add_folder"),
  library_remove_folder: () => notInTheBrowser("library_remove_folder"),
  library_open_path: () => notInTheBrowser("library_open_path"),
  // The online library is the desktop build's (`specs/0138-template-library`, ADR 0085 decision 2):
  // the browser build sends nothing and its Library tab says so.
  online_add: () => notInTheBrowser("online_add"),
  online_add_ready: () => notInTheBrowser("online_add_ready"),
  online_add_ready_stitch_fonts: () => notInTheBrowser("online_add_ready_stitch_fonts"),
  online_font_install: () => notInTheBrowser("online_font_install"),
  online_installed_set: () => notInTheBrowser("online_installed_set"),
  online_installed_get: () => notInTheBrowser("online_installed_get"),
  online_font_picture: () => notInTheBrowser("online_font_picture"),
  online_remove: () => notInTheBrowser("online_remove"),
  online_set_token: () => notInTheBrowser("online_set_token"),
  online_forget_token: () => notInTheBrowser("online_forget_token"),
  online_open: () => notInTheBrowser("online_open"),
  online_add_cancel: () => notInTheBrowser("online_add_cancel"),
  online_search_begin: () => notInTheBrowser("online_search_begin"),
  online_search_source: () => notInTheBrowser("online_search_source"),
  online_thumbnail: () => notInTheBrowser("online_thumbnail"),
  online_icons: () => notInTheBrowser("online_icons"),
  online_icon_tiles: () => notInTheBrowser("online_icon_tiles"),
  library_browser_items: () => notInTheBrowser("library_browser_items"),
  online_load: () => notInTheBrowser("online_load"),
  online_template_origin: () => notInTheBrowser("online_template_origin"),
  online_icon_import: () => notInTheBrowser("online_icon_import"),
  online_open_licence: () => notInTheBrowser("online_open_licence"),
  recovery_list: () => notInTheBrowser("recovery_list"),
  recovery_begin: () => notInTheBrowser("recovery_begin"),
  recovery_write_asset: () => notInTheBrowser("recovery_write_asset"),
  recovery_write_copy: () => notInTheBrowser("recovery_write_copy"),
  recovery_delete_copy: () => notInTheBrowser("recovery_delete_copy"),
  recovery_end: () => notInTheBrowser("recovery_end"),
  recovery_read_copy: () => notInTheBrowser("recovery_read_copy"),
  recovery_asset_names: () => notInTheBrowser("recovery_asset_names"),
  recovery_read_asset: () => notInTheBrowser("recovery_read_asset"),
  recovery_file_base: () => notInTheBrowser("recovery_file_base"),
  connector_pairing: () => notInTheBrowser("connector_pairing"),
  connector_test: () => notInTheBrowser("connector_test"),
  connector_pair: () => notInTheBrowser("connector_pair"),
  connector_forget: () => notInTheBrowser("connector_forget"),
  connector_rotate: () => notInTheBrowser("connector_rotate"),
  connector_send_job: () => notInTheBrowser("connector_send_job"),
  connector_command: () => notInTheBrowser("connector_command"),
  connector_machine_config_command: () => notInTheBrowser("connector_machine_config_command"),
  connector_tool_table_command: () => notInTheBrowser("connector_tool_table_command"),
  connector_set_output: () => notInTheBrowser("connector_set_output"),
  connector_read_settings: () => notInTheBrowser("connector_read_settings"),
  connector_write_settings: () => notInTheBrowser("connector_write_settings"),
  connector_jog_hold: () => notInTheBrowser("connector_jog_hold"),
  connector_jog_keep: () => notInTheBrowser("connector_jog_keep"),
  connector_jog_release: () => notInTheBrowser("connector_jog_release"),
  connector_points: () => notInTheBrowser("connector_points"),
  connector_path_hold: () => notInTheBrowser("connector_path_hold"),
  connector_fire_test: () => notInTheBrowser("connector_fire_test"),
  connector_probe: () => notInTheBrowser("connector_probe"),
  connector_list_command: () => notInTheBrowser("connector_list_command"),
  connector_service_command: () => notInTheBrowser("connector_service_command"),
  connector_watch: () => notInTheBrowser("connector_watch"),
  connector_unwatch: () => undefined,
  cloud_discover_start: () => notInTheBrowser("cloud_discover_start"),
  cloud_discover_read: () => notInTheBrowser("cloud_discover_read"),
  cloud_discover_stop: () => undefined,
  cloud_confirm: () => notInTheBrowser("cloud_confirm"),
  cloud_me: () => notInTheBrowser("cloud_me"),
  cloud_sign_in_start: () => notInTheBrowser("cloud_sign_in_start"),
  cloud_sign_in_read: () => notInTheBrowser("cloud_sign_in_read"),
  cloud_sign_in_cancel: () => undefined,
  cloud_sign_out: () => notInTheBrowser("cloud_sign_out"),
  cloud_account: () => notInTheBrowser("cloud_account"),
  cloud_ticket: () => notInTheBrowser("cloud_ticket"),
  cloud_sessions: () => notInTheBrowser("cloud_sessions"),
  cloud_revoke: () => notInTheBrowser("cloud_revoke"),
  connector_discover_start: () => notInTheBrowser("connector_discover_start"),
  connector_discover_read: () => notInTheBrowser("connector_discover_read"),
  connector_discover_stop: () => undefined,
  connector_local_settings: () => notInTheBrowser("connector_local_settings"),
  connector_local_other_kind: () => notInTheBrowser("connector_local_other_kind"),
  connector_setup_read: () => notInTheBrowser("connector_setup_read"),
  connector_setup_apply: () => notInTheBrowser("connector_setup_apply"),
  connector_setup_first: () => notInTheBrowser("connector_setup_first"),
  connector_list_edit: () => notInTheBrowser("connector_list_edit"),
  connector_local_list_edit: () => notInTheBrowser("connector_local_list_edit"),
  connector_devices: () => notInTheBrowser("connector_devices"),
  connector_local_devices: () => notInTheBrowser("connector_local_devices"),
  connector_local_status: () => notInTheBrowser("connector_local_status"),
  connector_local_setup_read: () => notInTheBrowser("connector_local_setup_read"),
  connector_local_setup_apply: () => notInTheBrowser("connector_local_setup_apply"),
  connector_local_start: () => notInTheBrowser("connector_local_start"),
  connector_local_stop: () => notInTheBrowser("connector_local_stop"),
  connector_send_page_job: () => notInTheBrowser("connector_send_page_job"),
  connector_send_frame: () => notInTheBrowser("connector_send_frame"),
  connector_frame_loop_start: () => notInTheBrowser("connector_frame_loop_start"),
  connector_frame_loop_replace: () => notInTheBrowser("connector_frame_loop_replace"),
  connector_frame_loop_keep: () => notInTheBrowser("connector_frame_loop_keep"),
  connector_frame_loop_end: () => notInTheBrowser("connector_frame_loop_end"),
  connector_frame_loop_close: () => notInTheBrowser("connector_frame_loop_close"),
  list_machine_profiles: () => listBrowserRecords(MACHINES_PREFIX),
  write_machine_profile: (args) =>
    window.localStorage.setItem(`${MACHINES_PREFIX}${String(args?.id)}`, String(args?.text)),
  remove_machine_profile: (args) => window.localStorage.removeItem(`${MACHINES_PREFIX}${String(args?.id)}`),
  read_machine_choice: () => readStored(MACHINE_CHOICE_KEY),
  write_machine_choice: (args) => window.localStorage.setItem(MACHINE_CHOICE_KEY, String(args?.text)),
  read_machines_hidden: () => readStored(MACHINES_HIDDEN_KEY),
  write_machines_hidden: (args) => window.localStorage.setItem(MACHINES_HIDDEN_KEY, String(args?.text)),
  list_generator_presets: () => listBrowserRecords(GENERATOR_PRESETS_PREFIX),
  // A quota failure throws, so the session's save is refused with the reason (ADR 0105 decision 9).
  write_generator_preset: (args) =>
    window.localStorage.setItem(`${GENERATOR_PRESETS_PREFIX}${String(args?.id)}`, String(args?.text)),
  remove_generator_preset: (args) =>
    window.localStorage.removeItem(`${GENERATOR_PRESETS_PREFIX}${String(args?.id)}`),
  pick_palette_file: (args) => pickPaletteFile(Number(args?.limit ?? 256 * 1024)),
  // The CMYK profile (`specs/0022` R10): the file dialog (the picked file waits for its read), and
  // the browser's own copy in IndexedDB.
  pick_cmyk_profile_file: async (args) => {
    const picked = await pickPaletteFile(Number(args?.limit ?? 8 * 1024 * 1024), ".icc,.icm");
    pickedProfile = picked ? Uint8Array.from(picked.bytes) : null;
    return picked ? picked.name : null;
  },
  read_picked_cmyk_profile: () => {
    const bytes = pickedProfile ?? new Uint8Array(0);
    pickedProfile = null;
    return bytes.buffer;
  },
  read_cmyk_profile_name: () => readStoredProfileName(),
  read_cmyk_profile_bytes: () => readStoredProfileBytes(),
  write_cmyk_profile: (args) => writeStoredProfile(String(args?.name), args?.bytes as Uint8Array),
  forget_cmyk_profile: () => removeStoredProfile(),
  // The browser hands the file to its download; nothing more is shown on success (criterion 37).
  export_palette_file: (args) => {
    downloadText(String(args?.suggestedName ?? "palette.gpl"), String(args?.text));
    return true;
  },
  list_palettes: () => listBrowserRecords(PALETTES_PREFIX, "gpl"),
  // The old format 1 entries are only read, for the migration, and never written.
  list_legacy_palettes: () => listBrowserRecords(LEGACY_PALETTES_PREFIX),
  read_palette_store_marker: () => readStored(PALETTES_MARKER_KEY),
  write_palette_store_marker: () => window.localStorage.setItem(PALETTES_MARKER_KEY, '{ "format_version": 2 }\n'),
  // A quota failure throws, so the session's edit is refused with the reason (ADR 54aq decision 10).
  write_palette: (args) =>
    window.localStorage.setItem(`${PALETTES_PREFIX}${String(args?.id)}`, String(args?.text)),
  remove_palette: (args) => window.localStorage.removeItem(`${PALETTES_PREFIX}${String(args?.id)}`),
  read_palette_choice: () => readStored(PALETTE_CHOICE_KEY),
  write_palette_choice: (args) => window.localStorage.setItem(PALETTE_CHOICE_KEY, String(args?.text)),
  read_colour_history: () => readStored(COLOUR_HISTORY_KEY),
  write_colour_history: (args) => window.localStorage.setItem(COLOUR_HISTORY_KEY, String(args?.text)),
  list_tools: () => listBrowserRecords(TOOLS_PREFIX),
  write_tool: (args) => window.localStorage.setItem(`${TOOLS_PREFIX}${String(args?.id)}`, String(args?.text)),
  remove_tool: (args) => window.localStorage.removeItem(`${TOOLS_PREFIX}${String(args?.id)}`),
  list_materials: () => listBrowserRecords(MATERIALS_PREFIX),
  write_material: (args) => {
    const text = String(args?.text);
    const refusal = recordTextRefusal(text);
    if (refusal !== null) {
      throw new Error(refusal);
    }
    window.localStorage.setItem(`${MATERIALS_PREFIX}${String(args?.id)}`, text);
  },
  remove_material: (args) => window.localStorage.removeItem(`${MATERIALS_PREFIX}${String(args?.id)}`),
  read_material_order: () => readStored(MATERIAL_ORDER_KEY),
  write_material_order: (args) => window.localStorage.setItem(MATERIAL_ORDER_KEY, String(args?.text)),
  read_test_grid_choice: () => readStored(TEST_GRID_CHOICE_KEY),
  write_test_grid_choice: (args) => window.localStorage.setItem(TEST_GRID_CHOICE_KEY, String(args?.text)),
  read_retired_test_ids: () => readStored(RETIRED_TEST_IDS_KEY),
  write_retired_test_ids: (args) => window.localStorage.setItem(RETIRED_TEST_IDS_KEY, String(args?.text)),
  read_material_photo: (args) => browserPhotos.read_material_photo(args),
  write_material_photo: (args) => browserPhotos.write_material_photo(args),
  remove_material_photo: (args) => browserPhotos.remove_material_photo(args),
  export_formats_file: (args) => {
    downloadText("curvyo-formats.toml", String(args?.text));
    return true;
  },
  // The browser downloads the recovery code's text file; the desktop asks its save dialog.
  save_recovery_code_file: (args) => {
    downloadText(String(args?.name), String(args?.text));
    return true;
  },
  // The browser has no system fonts (`specs/0074-text-objects` criterion 16); its Curvyo fonts
  // are the files added in this browser, kept in IndexedDB (`specs/0075-font-library`
  // criterion 28).
  font_folder_list: () => listBrowserFonts(),
  system_font_list: () => [],
  font_bytes: (args) => browserFontBytes(String(args?.id)),
  // The browser picks and adds font files through `browserFonts` (File objects, no paths).
  pick_font_files: () => {
    throw new Error("the browser picks font files through browserFonts");
  },
  add_font_files: () => {
    throw new Error("the browser adds font files through browserFonts");
  },
  // The browser cannot read a local path (`specs/0087-image-clipboard-and-drop` criterion 6).
  read_local_files: () => [],
  add_dropped_fonts: () => {
    throw new Error("the browser adds dropped font files through browserFonts");
  },
  remove_font_files: (args) => removeBrowserFontFiles(args?.faces as { id: string; index: number }[]),
  // Fonts that arrived from the maker's other devices (`specs/0116-library-sync`); the browser
  // has no trash, so a font deleted elsewhere is removed as Remove removes it.
  add_synced_fonts: (args) => addBrowserSyncedFonts(args?.fonts as Parameters<typeof addBrowserSyncedFonts>[0]),
  // Ink/Stitch zips that arrived are kept in their own store (`specs/0160-embroidery` EM59).
  add_synced_stitch_fonts: (args) => addSyncedStitchFonts(args?.fonts as Parameters<typeof addSyncedStitchFonts>[0]),
  trash_font_files: (args) => removeBrowserFontFiles(args?.faces as { id: string; index: number }[]),
  // A font folder's documents from IndexedDB (`specs/0083-font-info-and-zip` criterion 4): the
  // first 1 MiB of a text, a PDF in a new tab from the stored bytes (no network request).
  read_font_document: async (args) => {
    const bytes = await browserDocumentBytes(String(args?.folder), String(args?.name));
    const limit = 1024 * 1024;
    return { text: new TextDecoder("utf-8").decode(bytes.slice(0, limit)), cut: bytes.byteLength > limit };
  },
  open_font_document: async (args) => {
    const bytes = await browserDocumentBytes(String(args?.folder), String(args?.name));
    const url = URL.createObjectURL(new Blob([bytes], { type: "application/pdf" }));
    window.open(url, "_blank", "noopener");
    window.setTimeout(() => URL.revokeObjectURL(url), 60_000);
  },
  // The font library file and the check cache sit beside the formats file (`0075` decisions 1, 5).
  read_font_library: () => readStored(FONT_LIBRARY_KEY),
  write_font_library: (args) => window.localStorage.setItem(FONT_LIBRARY_KEY, String(args?.text)),
  set_font_library_aside: () => {
    const text = readStored(FONT_LIBRARY_KEY);
    if (text !== null) {
      window.localStorage.setItem(`${FONT_LIBRARY_KEY}.broken`, text);
    }
    window.localStorage.removeItem(FONT_LIBRARY_KEY);
  },
  read_font_checks: () => readStored(FONT_CHECKS_KEY),
  write_font_checks: (args) => window.localStorage.setItem(FONT_CHECKS_KEY, String(args?.text)),
  // The browser's key custody (ADR 0040 decision 9, custody A of Frage 145): the identity and
  // every room's keys in IndexedDB, sealed by a non-extractable key (`deviceKeyStore`).
  read_device_keys: (args) => readDeviceKeys(browserKeys, String(args?.room ?? "")),
  // The browser's tab title names no share (the desktop build is slice 1).
  set_shared: () => undefined,
  set_view_only: () => undefined,
  write_document_keys: (args) => writeRoomKeys(browserKeys, String(args?.room), args?.keys as [number, string][]),
  // New workspace's Cancel removes the room's key record (`specs/yccg-cloud` c1, review R3).
  // The browser is a device (`specs/0096-own-devices-sync` criteria 33 to 40): its name defaults
  // to the browser and the system; its synced workspaces live in IndexedDB (`browserWorkspaces`).
  device_host_name: () => browserDeviceName(navigator.userAgent),
  // Joining a workspace by a `2.` link needs a folder (`0095`); the browser receives synced
  // workspaces only.
  pick_join_folder: () => ({ kind: "cancelled" }),
  start_joined_workspace: () => ({ kind: "refused", code: "not-found" }),
  // Make a workspace for this file is desktop only (`specs/0105` criterion 9).
  workspace_folder_for_file: () => {
    throw new Error("the browser makes no workspaces");
  },
  make_workspace_for_file: () => {
    throw new Error("the browser makes no workspaces");
  },
  // Recent documents need a file path: the browser build keeps none (`specs/39n4`).
  recent_documents: () => [],
  remove_recent_document: () => [],
  clear_recent_documents: () => undefined,
  open_recent_document: () => notInTheBrowser("open_recent_document"),
  recent_workspaces: ws("recent_workspaces"),
  remove_recent_workspace: ws("remove_recent_workspace"),
  pick_workspace: ws("pick_workspace"),
  open_recent_workspace: ws("open_recent_workspace"),
  // The browser's store holds every workspace: its row press opens by the store's position.
  open_synced_workspace: () => ({ kind: "refused", code: "not-found" }),
  close_workspace: ws("close_workspace"),
  scan_open_workspace: ws("scan_open_workspace"),
  apply_workspace_op: ws("apply_workspace_op"),
  read_workspace_document: ws("read_workspace_document"),
  confirm_workspace_document_opened: ws("confirm_workspace_document_opened"),
  probe_workspace_document: ws("probe_workspace_document"),
  workspace_marker_share: ws("workspace_marker_share"),
  write_workspace_marker_share: ws("write_workspace_marker_share"),
  clear_workspace_marker_share: ws("clear_workspace_marker_share"),
  workspace_marker_ended: ws("workspace_marker_ended"),
  end_workspace_marker_share: ws("end_workspace_marker_share"),
  write_workspace_id: ws("write_workspace_id"),
  workspace_room_tagged: ws("workspace_room_tagged"),
  mark_workspace_room_tagged: ws("mark_workspace_room_tagged"),
  replace_workspace_document: ws("replace_workspace_document"),
  write_workspace_index: ws("write_workspace_index"),
  scan_shared_workspace: ws("scan_shared_workspace"),
  keep_workspace_document: ws("keep_workspace_document"),
  restore_workspace_document: ws("restore_workspace_document"),
  read_deleted_document: ws("read_deleted_document"),
  write_deleted_document: ws("write_deleted_document"),
  register_synced_workspace: ws("register_synced_workspace"),
  create_synced_workspace: ws("create_synced_workspace"),
  find_workspace_copy: ws("find_workspace_copy"),
  forget_workspace: ws("forget_workspace"),
  workspace_summary: ws("workspace_summary"),
  read_device_group: ws("read_device_group"),
  write_device_group: ws("write_device_group"),
  remove_device_group: ws("remove_device_group"),
  prepare_synced_folder: ws("prepare_synced_folder"),
  pick_synced_folder: ws("pick_synced_folder"),
};

/** A workspace or device-group command of the browser's store (`browserWorkspaces`). */
function ws(name: string): (args?: Record<string, unknown>) => unknown {
  return (args) => {
    const command = browserWorkspaceCommands[name];
    if (!command) {
      throw "not-found";
    }
    return command(args);
  };
}

/** The browser's key custody. */
const browserKeys = browserKeyStore;

/** Same contract as Tauri's `invoke`. With `bytes`, they travel as a raw binary body and `args`
 * in a header (`curvyo-app`'s `raw_ipc`), so a file never crosses as a JSON number array; the
 * browser stand-in gets `{ ...args, bytes }`. */
export function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
  bytes?: Uint8Array,
): Promise<T> {
  // The pen page's host layer refuses what its window may not call, before the IPC.
  if (!windowAllows(WINDOW_ROLE, command)) {
    return Promise.reject(NOT_AVAILABLE_IN_THIS_WINDOW);
  }
  // Every connector command names the machine its profile holds (`specs/0177` MM13).
  args = withMachine(command, args);
  if (isTauri) {
    return bytes
      ? tauriInvoke<T>(command, bytes, { headers: { [ARGS_HEADER]: asciiJson(args ?? {}) } })
      : tauriInvoke<T>(command, args);
  }
  const handler = browserCommands[command];
  if (!handler) {
    return Promise.reject(new Error(`${command} is not available in the browser`));
  }
  try {
    return Promise.resolve(handler(bytes ? { ...args, bytes } : args) as T);
  } catch (error) {
    // A guarded storage access that fails is a rejected command, not a throw.
    return Promise.reject(error);
  }
}

/** A Tauri channel the host fills with messages (the Pen probe's native samples, ADR 0094); only
 * valid inside the desktop shell, so callers check `isTauri` first. */
export function messageChannel<T>(onMessage: (message: T) => void): unknown {
  const channel = new Channel<T>();
  channel.onmessage = onMessage;
  return channel;
}

/** Same contract as Tauri's `listen`. The browser has no host, so no event ever arrives. */
export function listen<T>(
  event: string,
  handler: EventCallback<T>,
): Promise<UnlistenFn> {
  // The pen window has no capability: it cannot listen, and the main window's events are not
  // its own (ADR 0096 A8).
  if (isTauri && WINDOW_ROLE === "main") {
    return tauriListen<T>(event, handler);
  }
  return Promise.resolve(() => undefined);
}

/** Why this browser cannot run the editor, or `null` if it can. */
export function unsupportedReason(): string | null {
  if (typeof WebAssembly === "undefined") {
    return "This browser has no WebAssembly support, which Curvyo needs.";
  }
  if (!document.createElement("canvas").getContext("webgl2")) {
    return "This browser or device has no WebGL 2, which Curvyo needs to draw. Try a current Chrome, Edge, Firefox or Safari with hardware acceleration on.";
  }
  return null;
}

/** Browser Export job file (`specs/0029-laser-job-preview-and-output` criterion 27): one Blob,
 * downloaded as `name`; the browser has no save dialog to cancel. */
export function downloadJobFile(name: string, bytes: Uint8Array): void {
  const url = URL.createObjectURL(new Blob([bytes.slice().buffer], { type: "text/plain" }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

/** Opens the pen window, or raises the open one; `true` when it was made now. The browser build
 * has none and answers "not available" (`specs/0158-pen-display` slice 2a criterion 1). */
export function openPenWindow(): Promise<boolean> {
  if (!isTauri) {
    return Promise.reject(NOT_AVAILABLE_IN_THIS_WINDOW);
  }
  return invoke<boolean>("pen_window_open");
}

/** Closes the pen window (Close of the project). */
export function closePenWindow(): Promise<void> {
  if (!isTauri) {
    return Promise.resolve();
  }
  return invoke<void>("pen_window_close");
}

/** The bytes of a channel message: raw bytes arrive as an `ArrayBuffer`, anything else as a
 * number array. */
export function channelBytes(message: unknown): Uint8Array {
  if (message instanceof ArrayBuffer) return new Uint8Array(message);
  if (message instanceof Uint8Array) return message;
  return Uint8Array.from(Array.isArray(message) ? (message as number[]) : []);
}

/** The link between the two windows of one project (ADR 0096 A5): this page's channel for the
 * other window's bundles, and the send of one bundle as a raw body. */
export const bridge = {
  watch(onMessage: (bytes: Uint8Array) => void): Promise<void> {
    if (!isTauri) {
      return Promise.reject(NOT_AVAILABLE_IN_THIS_WINDOW);
    }
    const channel = new Channel<unknown>();
    channel.onmessage = (message) => onMessage(channelBytes(message));
    return invoke<void>("bridge_watch", { onMessage: channel });
  },
  send(bytes: Uint8Array): Promise<void> {
    if (!isTauri || !windowAllows(WINDOW_ROLE, "bridge_send")) {
      return Promise.resolve();
    }
    return invoke<void>("bridge_send", {}, bytes);
  },
};
