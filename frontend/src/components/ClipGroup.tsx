import { Tooltip } from "radix-ui";

import { ClipGlyph } from "@/components/GroupGlyphs";
import { ActionNotice } from "@/components/ui/notice";
import { TOOLTIP_CLASS } from "@/components/ui/tooltip";
import type { ClipApi } from "@/hooks/useClip";
import {
  RELEASE_CLIP_DIMMED,
  RELEASE_CLIP_NAME,
  RELEASE_CLIP_RULE,
  SET_CLIP_NAME,
  SET_CLIP_RULE,
  setClipTitle,
} from "@/lib/clipText";

const BUTTON_CLASS =
  "flex size-7 shrink-0 items-center justify-center rounded-[5px] text-[var(--toolbar-icon)] outline-none focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] focus-visible:ring-offset-1 focus-visible:ring-offset-[var(--toolbar-bg)]";

const TOOLTIP_STYLE = {
  background: "var(--toolbar-bg)",
  color: "var(--toolbar-icon)",
  boxShadow: "var(--panel-elevation-shadow)",
};

function ClipButton({
  name,
  title,
  rule,
  note,
  enabled,
  glyph,
  onPress,
  onReturnFocus,
}: {
  name: string;
  title: string;
  rule: string;
  note: string | null;
  enabled: boolean;
  glyph: "set" | "release";
  onPress: () => void;
  onReturnFocus: () => void;
}) {
  return (
    <Tooltip.Root>
      <Tooltip.Trigger asChild>
        <button
          type="button"
          aria-label={name}
          // Not the `disabled` attribute: the button keeps its tooltip and its Tab stop.
          aria-disabled={!enabled}
          data-select-command={glyph === "set" ? "set-clip" : "release-clip"}
          onClick={(event) => {
            if (!enabled) {
              return;
            }
            onPress();
            // `detail` is 0 for Space and Enter, 1 or more for a click.
            if (event.detail > 0) {
              onReturnFocus();
            }
          }}
          className={`${BUTTON_CLASS} ${enabled ? "hover:bg-[var(--editor-accent-hover)]" : "opacity-40"}`}
        >
          <ClipGlyph command={glyph} />
        </button>
      </Tooltip.Trigger>
      <Tooltip.Portal>
        <Tooltip.Content side="bottom" sideOffset={6} className={TOOLTIP_CLASS} style={TOOLTIP_STYLE}>
          <div className="font-semibold">{title}</div>
          <div>{rule}</div>
          {note ? <div style={{ color: "var(--panel-muted-fg)" }}>{note}</div> : null}
        </Tooltip.Content>
      </Tooltip.Portal>
    </Tooltip.Root>
  );
}

/**
 * The Clip group of the Select bar (`specs/0067-clipping` criterion 1, UX notes 2.1 to 2.4): Set
 * clip and Release clip, always present, dimmed when they do not apply; a refusal of a press
 * shows 4 px under Set clip as an alert.
 */
export function ClipGroup({
  clip,
  mac,
  desktop,
  onReturnFocus,
}: {
  clip: ClipApi;
  mac: boolean;
  desktop: boolean;
  onReturnFocus: () => void;
}) {
  const { availability } = clip;
  return (
    <Tooltip.Provider delayDuration={400}>
      <div role="group" aria-label="Clip" className="relative flex items-center gap-1 py-1">
        <ClipButton
          name={SET_CLIP_NAME}
          title={setClipTitle(mac, desktop)}
          rule={SET_CLIP_RULE}
          note={availability.note}
          enabled={availability.setClip}
          glyph="set"
          onPress={() => clip.apply("set")}
          onReturnFocus={onReturnFocus}
        />
        <ClipButton
          name={RELEASE_CLIP_NAME}
          title={RELEASE_CLIP_NAME}
          rule={RELEASE_CLIP_RULE}
          note={availability.releaseClip ? null : RELEASE_CLIP_DIMMED}
          enabled={availability.releaseClip}
          glyph="release"
          onPress={() => clip.apply("release")}
          onReturnFocus={onReturnFocus}
        />
        {clip.notice ? (
          // The design system's "Action notice" in its refusal look, with its 12 px CircleAlert.
          <ActionNotice refusal maxWidth={320} className="absolute top-full left-0 z-50 mt-1">
            {clip.notice}
          </ActionNotice>
        ) : null}
      </div>
    </Tooltip.Provider>
  );
}
