import { useCallback, useMemo, useState } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";
import { flushGeneratorPresetWrites } from "@/lib/generatorPresetsFile";
import {
  type GeneratorTile,
  type PresetRowView,
  decodeGeneratorTiles,
  decodePresetRow,
  presetError,
  presetNotice,
} from "@/lib/generatorPresetsView";

type PresetsEditor = Pick<EditorSession, "getSession" | "sync" | "syncRevision">;

/** The generator presets as the block's row and the Library's set use them (`specs/0151` slice 3). */
export interface GeneratorPresetsApi {
  /** The block's preset row, `null` without a block. */
  row: PresetRowView | null;
  /** The Library's Generators set. */
  tiles: () => GeneratorTile[];
  /** The last apply's "changed to fit" notice, or a write failure (`alert`). */
  notice: { text: string; alert: boolean } | null;
  /** Save as preset; `name` empty for the automatic name. The new preset, or `null` when refused. */
  save: (name: string, keepContent: boolean) => { id: string; name: string } | null;
  apply: (id: string) => void;
  update: (id: string, keepContent: boolean) => void;
  /** The refusal reason, or `null` when renamed. */
  rename: (id: string, name: string) => string | null;
  remove: (id: string) => void;
  /** Places from the Library without arming; the reason it did not, or `""`. */
  place: (kind: string, preset: string | null) => string;
}

/** The preset row's state and commands; every change flushes the host writes and redraws. */
export function useGeneratorPresets(editor: PresetsEditor): GeneratorPresetsApi {
  const { getSession, sync, syncRevision } = editor;
  const [notice, setNotice] = useState<{ text: string; alert: boolean } | null>(null);
  const row = useMemo(() => {
    void syncRevision;
    const session = getSession();
    return session ? decodePresetRow(session.generator_presets_json()) : null;
  }, [getSession, syncRevision]);
  const tiles = useCallback(() => {
    const session = getSession();
    return session ? decodeGeneratorTiles(session.library_generators_json()) : [];
  }, [getSession]);
  const after = useCallback(() => {
    const session = getSession();
    sync();
    if (session) {
      void flushGeneratorPresetWrites(session).then((failure) => {
        if (failure !== null) {
          setNotice({ text: failure, alert: true });
        }
        sync();
      });
    }
  }, [getSession, sync]);
  const save = useCallback(
    (name: string, keepContent: boolean) => {
      const session = getSession();
      if (!session) return null;
      const answer = session.save_generator_preset(name, keepContent, Date.now());
      const error = presetError(answer);
      setNotice(error === null ? null : { text: error, alert: true });
      after();
      if (error !== null) return null;
      const parsed = JSON.parse(answer) as { id?: string; name?: string };
      return parsed.id ? { id: parsed.id, name: parsed.name ?? "" } : null;
    },
    [getSession, after],
  );
  const apply = useCallback(
    (id: string) => {
      const session = getSession();
      if (!session) return;
      const answer = session.apply_generator_preset(id);
      const error = presetError(answer);
      const text = error ?? presetNotice(answer);
      setNotice(text === "" ? null : { text, alert: false });
      after();
    },
    [getSession, after],
  );
  const update = useCallback(
    (id: string, keepContent: boolean) => {
      const error = presetError(getSession()?.update_generator_preset(id, keepContent, Date.now()) ?? "");
      setNotice(error === null ? null : { text: error, alert: true });
      after();
    },
    [getSession, after],
  );
  const rename = useCallback(
    (id: string, name: string) => {
      const error = presetError(getSession()?.rename_generator_preset(id, name, Date.now()) ?? "");
      after();
      return error;
    },
    [getSession, after],
  );
  const remove = useCallback(
    (id: string) => {
      getSession()?.delete_generator_preset(id);
      after();
    },
    [getSession, after],
  );
  const place = useCallback(
    (kind: string, preset: string | null) => {
      const reason = getSession()?.place_from_library(kind, preset ?? "", false, 0, 0) ?? "";
      sync();
      return reason;
    },
    [getSession, sync],
  );
  return { row, tiles, notice, save, apply, update, rename, remove, place };
}
