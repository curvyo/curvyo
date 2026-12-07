import { ToggleGroup, type ToggleOption } from "@/components/ui/toggle-group";
import type { QrCodeToolApi } from "@/hooks/useQrCodeTool";

/** The item's width: its word plus 24 px, so the text stays on one line. */
function itemWidth(label: string): number {
  const context = document.createElement("canvas").getContext("2d");
  if (!context) {
    return 84;
  }
  context.font = `14px ${getComputedStyle(document.body).fontFamily}`;
  return Math.ceil(context.measureText(label).width) + 24;
}

/**
 * The QR code tool's bar (`specs/nnm2-qr-code-tool` `ux-notes.md` 2): one pill with the group
 * "Code", a toggle per symbology, exactly one pressed. Nothing else: the settings of a code are the
 * Generator block of the Style tab. Arrows move and pick; Escape gives the keyboard back to the
 * canvas, where the next Escape leaves the tool.
 */
export function QrCodeBar({ api, onReturnFocus }: { api: QrCodeToolApi; onReturnFocus: () => void }) {
  if (api.kinds.length === 0) {
    return null;
  }
  const options: ToggleOption<string>[] = api.kinds.map((kind) => ({
    value: kind.id,
    label: kind.label,
    tooltip: "",
    icon: null,
    text: kind.label,
    width: itemWidth(kind.label),
  }));
  return (
    <div
      data-placement-keeps
      className="pointer-events-auto flex min-h-9 max-w-full min-w-0 items-center rounded-[8px] px-2 py-1"
      style={{ background: "var(--toolbar-bg)", boxShadow: "var(--panel-elevation-shadow)" }}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onReturnFocus();
        }
      }}
    >
      <ToggleGroup<string>
        label="Code"
        options={options}
        value={api.kind === "" ? null : api.kind}
        onChange={(kind) => api.pick(kind)}
        itemWidth={84}
        tooltipSide="bottom"
        bar
        wrap
        onReturnFocus={onReturnFocus}
      />
    </div>
  );
}
