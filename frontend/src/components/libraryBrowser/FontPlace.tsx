// A stitch font's place in the library browser (`specs/0160-embroidery` UX notes 28.4): the
// specimen and the font sewn in its own stitches, each on a white card, then the facts the tile
// said. It is fetched when the place opens, not for tiles. Back (Escape, Alt+Left) leaves it.
import { useEffect, useRef, useState } from "react";

import { FontSpecimen } from "@/components/libraryBrowser/FontSpecimen";
import { TEXT_LINK_CLASS } from "@/components/ui/looks";
import type { FontPlaceOf } from "@/lib/libraryBrowserStore";
import { onlineFontPicture } from "@/lib/onlineApi";

const CARD = "rounded-[8px] border border-[var(--tile-edge)] bg-[var(--tile-bg)] p-4";

function StitchPreview({ font }: { font: FontPlaceOf }) {
  const [state, setState] = useState<{ url: string } | "failed" | null>(null);
  useEffect(() => {
    let live = true;
    let made: string | null = null;
    void onlineFontPicture(font.host, font.path.join("/"), "stitch_preview").then(
      (bytes) => {
        if (!live) {
          return;
        }
        if (bytes.length === 0) {
          setState("failed");
          return;
        }
        made = URL.createObjectURL(new Blob([bytes as BlobPart], { type: "image/png" }));
        setState({ url: made });
      },
      () => live && setState("failed"),
    );
    return () => {
      live = false;
      if (made) {
        URL.revokeObjectURL(made);
      }
    };
  }, [font.host, font.path]);
  if (state === "failed") {
    return <p className="mt-6 text-sm text-[var(--panel-muted-fg)]">Offline.</p>;
  }
  return (
    <div className={`${CARD} mt-3 flex justify-center`}>
      {state ? (
        <img src={state.url} alt={`${font.name} sewn in its own stitches`} draggable={false} className="max-w-full" style={{ maxWidth: 1200 }} />
      ) : (
        <span aria-hidden className="block h-8 w-1/2 rounded-[3px] bg-[var(--tile-skeleton)]" />
      )}
    </div>
  );
}

export function FontPlace({ font, onLicence }: { font: FontPlaceOf; onLicence: (url: string) => void }) {
  const regionRef = useRef<HTMLDivElement>(null);
  useEffect(() => regionRef.current?.focus({ preventScroll: true }), []);
  const rows: [string, React.ReactNode][] = [
    [
      "Licence",
      font.licence ? (
        font.licenceUrl ? (
          <button type="button" className={TEXT_LINK_CLASS} onClick={() => onLicence(font.licenceUrl)}>
            {font.licence}
          </button>
        ) : (
          font.licence
        )
      ) : (
        ""
      ),
    ],
    ["Font licence", font.fontLicence],
    ["Author", font.author],
    ["Credit", font.credit],
    ["Glyphs", font.glyphs > 0 ? String(font.glyphs) : ""],
    ["Sizes", font.sizes],
    ["Files", font.files],
  ];
  return (
    <div
      ref={regionRef}
      role="region"
      aria-label={`Font ${font.name}`}
      tabIndex={0}
      className="min-h-0 flex-1 overflow-y-auto bg-[var(--panel-bg)] p-4 text-sm text-[var(--toolbar-icon)] outline-none [overscroll-behavior:contain] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-inset"
    >
      <div className="max-w-[640px] select-text">
        <div className={`${CARD} flex justify-center`} style={{ height: 160 }}>
          <FontSpecimen host={font.host} path={font.path.join("/")} name={font.name} width={600} height={128} />
        </div>
        <StitchPreview font={font} />
        <dl className="mt-4 grid grid-cols-[96px_1fr] gap-y-1">
          {rows
            .filter(([, value]) => value !== "")
            .map(([label, value]) => (
              <div key={label} className="contents">
                <dt className="text-[var(--panel-muted-fg)]">{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
        </dl>
      </div>
    </div>
  );
}
