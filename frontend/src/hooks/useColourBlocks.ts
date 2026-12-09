import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import type { StylePanelApi } from "@/hooks/useStylePanel";
import { type ColourBlocksView, type ColourSide, decodeColourBlocks } from "@/lib/colourBlocksView";
import { forgetCmykProfile, loadCmykProfile } from "@/lib/cmykProfile";
import { type ModelView, decodeModelView } from "@/lib/colourModels";
import { gplLimit } from "@/lib/editorSession";
import {
  type PaletteNotice,
  importNotice,
  notReadText,
  notSavedText,
  exportNotice,
  refusalNotice,
} from "@/lib/gplNotices";
import { flushPaletteWrites, refreshPalettes } from "@/lib/palettesFile";
import { invoke } from "@/platform/host";

type ColourEditor = Pick<EditorSession, "getSession" | "sync" | "syncRevision">;

/** How long a refused write's notice stays, ms (UX notes U10). */
export const REFUSAL_MS = 8000;

/** The colour block's palettes, history and old colours as the panel uses them
 * (`specs/0022-color-management`). */
export interface ColourBlocksApi {
  /** The block's view, `null` without a session. */
  view: ColourBlocksView | null;
  /** The Picker tab's value fields per paint (`specs/0022` R10), `null` without a session. */
  models: { stroke: ModelView; fill: ModelView } | null;
  /** Chooses the model of the strip, for both blocks. */
  setModel: (name: string) => void;
  /** A tick of a drag on field `index`. */
  previewField: (side: ColourSide, index: number, value: number) => void;
  /** The release of a drag: one commit. */
  settleField: () => void;
  /** Enter or Tab: `"committed"`, `"unchanged"` or `"invalid:<code>"`. */
  submitField: (side: ColourSide, index: number, text: string) => string;
  /** An arrow key on a field: whole units, one commit. */
  stepField: (side: ColourSide, index: number, steps: number) => void;
  /** Load CMYK profile…: `""` when taken or cancelled, else shown in the block's notice slot. */
  loadProfile: (side: ColourSide) => Promise<void>;
  /** Forget profile. */
  forgetProfile: () => Promise<void>;
  /** The refusal of the last write ("Not saved: browser storage is full."), for 8 s. */
  notice: string | null;
  /** A click or Enter on a swatch: one commit and one undo step. */
  applySwatch: (side: ColourSide, hex: string) => void;
  /** A click or Enter on an entry of a palette: the entry's thread link goes with the colour. */
  applyEntry: (side: ColourSide, palette: string, index: number) => void;
  /** The old button: every object takes its own old colour. */
  restoreOld: (side: ColourSide) => void;
  /** Reads the lists again (a Palette or History tab was shown). */
  refresh: () => void;
  selectPalette: (id: string) => void;
  /** The id of the new palette, `""` when refused. */
  newPalette: () => string;
  /** The id of the copy, `""` when refused; entries beyond 512 are reported in the block. */
  copyPalette: (source: string, side: ColourSide) => string;
  /** Add to my palettes: the id of the new user palette, `""` when refused. */
  addToMyPalettes: (id: string, side: ColourSide) => string;
  /** `""` when renamed, else the inline message. */
  renamePalette: (id: string, typed: string) => string;
  deletePalette: (id: string) => void;
  /** `""` when added, else the cause. */
  addCurrent: (side: ColourSide) => string;
  removeEntry: (id: string, index: number) => void;
  /** Sets the name of an entry; an empty text clears it (criterion 47). */
  setEntryName: (id: string, index: number, text: string) => void;
  moveEntry: (id: string, from: number, to: number) => void;
  /** Pick color into palette: starts picking from the drawing, or ends it when it is on. */
  togglePalettePick: () => void;
  /** Ends a pick into the palette (a tab, list or palette change). */
  endPalettePick: () => void;
  /** What the last pick did, once: the entry that is now current and whether it was added. */
  takePalettePick: () => { added: boolean; index: number } | null;
  /** A status notice of a block ("Already in the palette"). */
  notify: (side: ColourSide, text: string) => void;
  /** The report, refusal or export notice of the block whose button was pressed. */
  fileNotice: { side: ColourSide; notice: PaletteNotice } | null;
  clearFileNotice: () => void;
  /** Import palette…: the id of the new palette, `""` when cancelled or refused. */
  importPalette: (side: ColourSide) => Promise<string>;
  /** Export palette…: whether the file was written or handed to the download. */
  exportPalette: (side: ColourSide) => Promise<boolean>;
}

/** The Style panel's drag gesture, which the model fields' drags and Home/End join. */
type PanelGesture = Pick<StylePanelApi, "previewTick" | "settle">;

/** The colour block's state and commands. `styleView` is the Style panel's snapshot: the view is
 * read again whenever the panel's own is, so an edit made there shows here at once. */
export function useColourBlocks(editor: ColourEditor, styleView: unknown, gesture: PanelGesture): ColourBlocksApi {
  const { getSession, sync, syncRevision } = editor;
  const { previewTick, settle } = gesture;
  const [local, setLocal] = useState(0);
  const bump = useCallback(() => setLocal((n) => n + 1), []);
  const [notice, setNotice] = useState<string | null>(null);
  const [fileNotice, setFileNotice] = useState<{ side: ColourSide; notice: PaletteNotice } | null>(null);
  // A dialog is open or a read or write runs: further presses are ignored (UX notes U14).
  const busy = useRef(false);
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const view = useMemo(() => {
    const session = getSession();
    return session ? decodeColourBlocks(session.colour_blocks_json()) : null;
  }, [getSession, syncRevision, local, styleView]);

  const models = useMemo(() => {
    const session = getSession();
    if (!session) {
      return null;
    }
    const stroke = decodeModelView(session.colour_model_json("stroke"));
    const fill = decodeModelView(session.colour_model_json("fill"));
    return stroke && fill ? { stroke, fill } : null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [getSession, syncRevision, local, styleView]);

  // Every write the session queued is performed after the view that holds it was drawn.
  useEffect(() => {
    const session = getSession();
    if (!session) {
      return;
    }
    void flushPaletteWrites(session).then((result) => {
      if (result.failure !== null) {
        setNotice(result.failure);
      }
      if (result.wrote) {
        bump();
      }
    });
  }, [getSession, view, bump]);
  useEffect(() => {
    if (notice === null) {
      return undefined;
    }
    const timer = window.setTimeout(() => setNotice(null), REFUSAL_MS);
    return () => window.clearTimeout(timer);
  }, [notice]);

  // Stable, so a tab that reads the lists when it is shown does so once per showing.
  const refresh = useCallback(() => {
    const session = getSession();
    if (session) {
      void refreshPalettes(session).then(bump);
    }
  }, [getSession, bump]);

  const clearFileNotice = useCallback(() => setFileNotice(null), []);
  const importPalette = useCallback(
    async (side: ColourSide): Promise<string> => {
      const session = getSession();
      if (!session || busy.current) {
        return "";
      }
      busy.current = true;
      try {
        setFileNotice(null);
        let picked: { name: string; bytes: number[] } | null;
        try {
          picked = await invoke<{ name: string; bytes: number[] } | null>("pick_palette_file", {
            limit: gplLimit(),
          });
        } catch (error) {
          setFileNotice({ side, notice: refusalNotice(notReadText(error)) });
          return "";
        }
        if (picked === null) {
          return "";
        }
        const answer = JSON.parse(session.import_gpl(Uint8Array.from(picked.bytes), picked.name, Date.now())) as
          | { error: string }
          | { id: string; count: number; unreadable: number; duplicates: number; beyond: number; namesCut: number };
        if ("error" in answer) {
          setFileNotice({ side, notice: refusalNotice(answer.error) });
          return "";
        }
        const report = importNotice(answer);
        setFileNotice(report ? { side, notice: report } : null);
        bump();
        return answer.id;
      } finally {
        busy.current = false;
      }
    },
    [getSession, bump],
  );
  const exportPalette = useCallback(
    async (side: ColourSide): Promise<boolean> => {
      const session = getSession();
      const active = decodeColourBlocks(session?.colour_blocks_json() ?? "")?.active;
      if (!session || active === undefined || active === null || busy.current) {
        return false;
      }
      busy.current = true;
      try {
        setFileNotice(null);
        const file = JSON.parse(session.export_gpl(active)) as
          | { error: string }
          | { fileName: string; text: string; flattened: number };
        if ("error" in file) {
          return false;
        }
        try {
          const written = await invoke<boolean>("export_palette_file", {
            suggestedName: file.fileName,
            text: file.text,
          });
          if (written) {
            const report = exportNotice(file.flattened);
            setFileNotice(report ? { side, notice: report } : null);
          }
          return written;
        } catch (error) {
          setFileNotice({ side, notice: refusalNotice(notSavedText(error)) });
          return false;
        }
      } finally {
        busy.current = false;
      }
    },
    [getSession],
  );

  return useMemo<ColourBlocksApi>(() => {
    const run = <T,>(call: (session: NonNullable<ReturnType<typeof getSession>>) => T, none: T): T => {
      const session = getSession();
      if (!session) {
        return none;
      }
      const result = call(session);
      bump();
      return result;
    };
    const now = () => Date.now();
    // What a copy left out (criterion 74): "{n} beyond 512".
    const reportBeyond = (side: ColourSide) => {
      const beyond = getSession()?.take_copy_beyond() ?? 0;
      if (beyond > 0) {
        const text = `${beyond} beyond 512`;
        setFileNotice({ side, notice: { text, spoken: `${text}.`, refusal: false } });
      }
    };
    return {
      view,
      models,
      setModel: (name) => {
        run((s) => s.set_colour_model(name), false);
      },
      // A drag, Home and End join the panel's gesture: one commit at the release or key-up.
      previewField: (side, index, value) => previewTick((s) => s.preview_colour_field(side, index, value)),
      settleField: settle,
      submitField: (side, index, text) => {
        const outcome = run((s) => s.set_colour_field_text(side, index, text), "unchanged");
        sync();
        return outcome;
      },
      // An arrow key previews from the value shown; the key-up commits once (as the Width field).
      stepField: (side, index, steps) => previewTick((s) => s.step_colour_field(side, index, steps)),
      loadProfile: async (side) => {
        const session = getSession();
        if (!session || busy.current) {
          return;
        }
        busy.current = true;
        try {
          setFileNotice(null);
          const refusal = await loadCmykProfile(session);
          if (refusal !== "") {
            setFileNotice({ side, notice: refusalNotice(refusal) });
          }
          bump();
        } finally {
          busy.current = false;
        }
      },
      forgetProfile: async () => {
        const session = getSession();
        if (session) {
          setFileNotice(null);
          await forgetCmykProfile(session);
          bump();
        }
      },
      notice,
      applyEntry: (side, palette, index) => {
        setNotice(null);
        run((s) => s.apply_palette_entry(side, palette, index), false);
        sync();
      },
      applySwatch: (side, hex) => {
        setNotice(null);
        run((s) => s.apply_colour_swatch(side, hex), false);
        sync();
      },
      restoreOld: (side) => {
        setNotice(null);
        run((s) => s.restore_old_colours(side), false);
        sync();
      },
      refresh,
      togglePalettePick: () => {
        run((s) => s.begin_colour_pick("palette"), undefined);
        sync();
      },
      endPalettePick: () => {
        run((s) => s.end_colour_pick(), undefined);
        sync();
      },
      takePalettePick: () => {
        const text = getSession()?.take_palette_pick() ?? "";
        return text === "" ? null : (JSON.parse(text) as { added: boolean; index: number });
      },
      notify: (side, text) => setFileNotice({ side, notice: { text, spoken: `${text}.`, refusal: false } }),
      selectPalette: (id) => {
        setFileNotice(null);
        run((s) => s.select_palette(id), false);
      },
      newPalette: () => run((s) => s.new_palette(now()), ""),
      copyPalette: (source, side) => {
        const id = run((s) => s.copy_palette(source, now()), "");
        reportBeyond(side);
        return id;
      },
      addToMyPalettes: (id, side) => {
        const added = run((s) => s.add_to_my_palettes(id, now()), "");
        reportBeyond(side);
        return added;
      },
      renamePalette: (id, typed) => run((s) => s.rename_palette(id, typed, now()), ""),
      deletePalette: (id) => {
        run((s) => s.delete_palette(id), false);
      },
      addCurrent: (side) => run((s) => s.add_current_colour(side, now()), "No such color"),
      setEntryName: (id, index, text) => {
        run((s) => s.set_palette_entry_name(id, index, text, now()), false);
      },
      removeEntry: (id, index) => {
        run((s) => s.remove_palette_entry(id, index, now()), false);
      },
      moveEntry: (id, from, to) => {
        run((s) => s.move_palette_entry(id, from, to, now()), false);
      },
      fileNotice,
      clearFileNotice,
      importPalette,
      exportPalette,
    };
  }, [view, models, notice, getSession, sync, bump, refresh, fileNotice, clearFileNotice, importPalette, exportPalette, previewTick, settle]);
}

/** The block's state for the Stroke and Fill sections; `null` where there is none (a section
 * outside the Properties panel keeps its plain colour row). */
export const ColourBlocksContext = createContext<ColourBlocksApi | null>(null);

export function useColourBlocksContext(): ColourBlocksApi | null {
  return useContext(ColourBlocksContext);
}
