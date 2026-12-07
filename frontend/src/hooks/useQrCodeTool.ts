import { useCallback, useMemo } from "react";

import type { EditorSession } from "@/hooks/useEditorSession";

type QrCodeEditor = Pick<EditorSession, "getSession" | "sync" | "syncRevision">;

/** One symbology of the QR code tool's bar. */
export interface QrCodeKind {
  /** `<extension>/<kind>`. */
  id: string;
  label: string;
  /** The kind waits for the included sans (ADR 0092 §3.4); a press still arms it. */
  loading: boolean;
}

/** The QR code tool's bar: the symbologies and the armed one (`specs/nnm2-qr-code-tool` criterion 3). */
export interface QrCodeToolApi {
  /** The code family in manifest order; empty while the code kinds are off (no rail button). */
  kinds: QrCodeKind[];
  /** The armed symbology, `""` while the tool is not the active one. */
  kind: string;
  /** A press on a symbology: arms it. */
  pick: (kind: string) => void;
}

/** The decoder of `qr_code_kinds_json`: only well-formed entries. */
export function decodeQrCodeKinds(text: string): QrCodeKind[] {
  try {
    const raw: unknown = JSON.parse(text);
    if (!Array.isArray(raw)) return [];
    return raw.flatMap((entry: unknown) => {
      const one = entry as { id?: unknown; label?: unknown; loading?: unknown } | null;
      return one && typeof one.id === "string" && typeof one.label === "string"
        ? [{ id: one.id, label: one.label, loading: one.loading === true }]
        : [];
    });
  } catch {
    return [];
  }
}

/** The QR code tool's state; the session holds every rule (`session/generators.rs`). */
export function useQrCodeTool(editor: QrCodeEditor): QrCodeToolApi {
  const { getSession, sync, syncRevision } = editor;
  const kinds = useMemo(() => {
    void syncRevision;
    const session = getSession();
    return session ? decodeQrCodeKinds(session.qr_code_kinds_json()) : [];
  }, [getSession, syncRevision]);
  const kind = useMemo(() => {
    void syncRevision;
    return getSession()?.generator_kind() ?? "";
  }, [getSession, syncRevision]);
  const pick = useCallback(
    (next: string) => {
      getSession()?.set_qr_code_kind(next);
      sync();
    },
    [getSession, sync],
  );
  return { kinds, kind, pick };
}
