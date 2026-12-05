import { Columns3, Eye, EyeOff, Info, TriangleAlert } from "lucide-react";
import { useId, useLayoutEffect, useRef, useState } from "react";

import { IconButton } from "@/components/ui/icon-button";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { Tooltip } from "@/components/ui/tooltip";
import { fieldLabelWidth } from "@/lib/fieldLabelWidth";
import type { GeneratedRow, ProblemFix, ProblemTier } from "@/lib/generatedView";
import { inputTraits } from "@/lib/qrContentView";
import { showName } from "@/lib/qrSecret";
import { placeholderOf } from "@/lib/qrSeries";
import { useDraftField } from "@/hooks/useDraftField";
import type { GeneratorBlockApi } from "@/hooks/useGenerators";

const BORDER = "1px solid color-mix(in srgb, var(--toolbar-icon) 60%, transparent)";

/**
 * The line under a field that has a problem (`specs/0170-qr-studio` UX notes section 3.2): an error
 * in the invalid colour, a warning in the contrast-line look, an info muted; the sentence names the
 * rule and never the content; the fix is a real button at the end of the line.
 */
export function ProblemLine({
  id,
  tier,
  text,
  fix,
  onFix,
}: {
  id: string;
  tier: ProblemTier;
  text: string;
  fix?: ProblemFix | null;
  onFix?: (fix: ProblemFix) => void;
}) {
  const Glyph = tier === "info" ? Info : TriangleAlert;
  const colour =
    tier === "error" ? "var(--field-invalid)" : tier === "warning" ? "var(--toolbar-icon)" : "var(--panel-muted-fg)";
  return (
    <p id={id} role="status" data-problem-tier={tier} className="flex items-start gap-1 text-xs" style={{ color: colour }}>
      <Glyph {...SMALL_GLYPH} className="mt-[2px] shrink-0" aria-hidden="true" />
      <span>
        {text}
        {fix && onFix ? (
          <>
            {" "}
            <button
              type="button"
              className="rounded-[2px] text-[var(--editor-accent)] outline-none hover:underline focus-visible:underline focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              onClick={() => onFix(fix)}
            >
              {fix.label}
            </button>
          </>
        ) : null}
      </span>
    </p>
  );
}

/**
 * A text field of the QR studio's forms (`specs/0170-qr-studio` UX notes section 3.1): a one-line
 * field with its label inside the left edge, or a multi-line field with its label as a caption above
 * it. It keeps exactly what was typed, valid or not, in a local draft: a keystroke regenerates
 * nothing; the draft is written as one undo step on Enter or Ctrl+Enter, Tab, a press elsewhere and
 * after a short pause in typing, Escape restores. The problem line under it is lasting and has the
 * fix button.
 */
export function GeneratorTextField({
  row,
  api,
  onReturnFocus,
  multiline,
  mono = false,
  placeholder,
  ariaLabel,
  hideCaption = false,
  secret,
  onPasteText,
  derived = false,
}: {
  row: GeneratedRow;
  api: GeneratorBlockApi;
  onReturnFocus: () => void;
  multiline: boolean;
  mono?: boolean;
  /** One example of the format of a required field, or "Optional". */
  placeholder?: string;
  ariaLabel?: string;
  /** A multi-line field that is the content itself has no caption above it. */
  hideCaption?: boolean;
  /** A password field: masked until Show, with the Show button inside its right edge (UX notes 3.4). */
  secret?: { shown: boolean; onToggle: () => void };
  /** Called with the pasted text before it lands in the field; `true` means the paste was handled
   * (a pasted position fills both coordinate fields) and the field keeps its text. */
  onPasteText?: (text: string) => boolean;
  /** The placeholder is a value the generator derives (the formatted name), drawn in the derived colour. */
  derived?: boolean;
}) {
  const stored = typeof row.value === "string" ? row.value : "";
  const { draft, type, finish, revert } = useDraftField(stored, (text) => {
    api.setValue(row.key, text);
  });
  const field = useRef<HTMLTextAreaElement | HTMLInputElement>(null);
  const reason = useId();
  const [inset, setInset] = useState(0);
  const [picking, setPicking] = useState(false);
  // While a series runs a one-line content field can be mapped to a column (`0170` criterion 64).
  const series = api.view?.series ?? null;
  const columns = series && series.source !== "none" && !multiline && row.editable && row.content ? series.names : [];
  const sample = (name: string) => series?.table?.columns.find((column) => column.name === name)?.sample ?? null;
  const hint = row.kind.kind === "text" ? row.kind.input : undefined;
  const traits = inputTraits(hint);
  // The text starts 8 px after the measured label (the NumberField anatomy applied to text).
  useLayoutEffect(() => {
    setInset(multiline ? 0 : Math.ceil(6 + fieldLabelWidth(row.label) + 8));
  }, [multiline, row.label]);
  useLayoutEffect(() => {
    const element = field.current;
    if (multiline && element instanceof HTMLTextAreaElement) {
      element.style.height = "0px";
      element.style.height = `${Math.min(108, Math.max(28, element.scrollHeight))}px`;
    }
  }, [draft, multiline]);
  const problem = row.problem;
  const tier = row.problemTier ?? "error";
  const invalid = problem !== null && tier === "error";
  const border = invalid ? "2px solid var(--field-invalid)" : BORDER;
  const common = {
    "data-generator-text": row.key,
    "data-qr-field": row.key,
    "aria-label": ariaLabel ?? row.label,
    "aria-invalid": invalid,
    "aria-describedby": problem !== null ? reason : undefined,
    value: draft,
    // A row that reads only (the Crypto network, the zone of an event) shows its stored text.
    readOnly: !row.editable,
    spellCheck: false,
    autoComplete: "off",
    inputMode: traits.inputMode,
    placeholder,
    onFocus: (event: { currentTarget: HTMLElement }) => {
      if (event.currentTarget.matches(":focus-visible") && "select" in event.currentTarget) {
        (event.currentTarget as HTMLInputElement).select();
      }
    },
    onBlur: finish,
    onKeyUp: (event: { stopPropagation: () => void }) => event.stopPropagation(),
    onPaste: (event: React.ClipboardEvent) => {
      if (onPasteText?.(event.clipboardData.getData("text"))) {
        event.preventDefault();
      }
    },
  };
  const onKeyDown = (event: React.KeyboardEvent) => {
    // Every key typed here stays here: tool letters, Delete and undo never reach the canvas.
    event.stopPropagation();
    const leave = multiline ? event.key === "Enter" && (event.ctrlKey || event.metaKey) : event.key === "Enter";
    if (leave) {
      event.preventDefault();
      finish();
      onReturnFocus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      revert();
      (event.currentTarget as HTMLElement).blur();
    }
  };
  const onChange = (text: string) => {
    // A pasted line break is a space in a one-line field.
    type(multiline ? text : text.replace(/\r?\n/g, " "));
  };
  const monoClass = mono ? "font-mono text-xs" : "text-sm";
  return (
    <div className="flex w-[244px] flex-col gap-1" data-qr-form-row={row.key}>
      {multiline ? (
        <>
          {hideCaption ? null : (
            <label className="text-xs text-[var(--panel-muted-fg)]" htmlFor={`${reason}-field`}>
              {row.label}
            </label>
          )}
          <textarea
            {...common}
            id={`${reason}-field`}
            ref={field as React.RefObject<HTMLTextAreaElement>}
            rows={1}
            onChange={(event) => onChange(event.target.value)}
            onKeyDown={onKeyDown}
            className={`box-border w-[244px] resize-none break-all rounded-[5px] bg-white px-2 py-[5px] leading-[18px] text-black outline-none focus:border-[var(--editor-accent)] ${monoClass}`}
            style={{ border, minHeight: 28, maxHeight: 108 }}
          />
        </>
      ) : (
        <div className="relative h-7 w-[244px]">
          <span
            aria-hidden="true"
            className="pointer-events-none absolute top-0 left-[6px] flex h-7 items-center text-xs text-[var(--panel-muted-fg)]"
          >
            {row.label}
          </span>
          <input
            {...common}
            type={secret && !secret.shown ? "password" : "text"}
            ref={field as React.RefObject<HTMLInputElement>}
            onChange={(event) => onChange(event.target.value)}
            onKeyDown={onKeyDown}
            className={`box-border h-7 w-[244px] rounded-[5px] bg-white pr-2 text-black outline-none focus:border-[var(--editor-accent)] ${monoClass} ${traits.rightAligned ? "text-right tabular-nums" : ""} ${derived ? "placeholder:text-[var(--field-derived-fg)]" : ""}`}
            style={{ border, paddingLeft: inset, paddingRight: secret || columns.length > 0 ? 30 : undefined }}
          />
          {columns.length > 0 && !secret ? (
            <span className="absolute top-[2px] right-[2px]">
              <Tooltip side="left" content={`Column for ${row.label}`}>
                <IconButton
                  icon={Columns3}
                  size={24}
                  data-qr-column-pick={row.key}
                  aria-expanded={picking}
                  aria-label={`Column for ${row.label}`}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => setPicking(!picking)}
                />
              </Tooltip>
              {picking ? (
                <ul
                  role="listbox"
                  aria-label={`Columns for ${row.label}`}
                  className="absolute top-full right-0 z-10 m-0 mt-1 flex max-h-48 w-[244px] list-none flex-col overflow-y-auto rounded-[5px] bg-popover p-1 shadow-[var(--panel-elevation-shadow)]"
                >
                  {columns.map((name) => (
                    <li key={name} role="option" aria-selected={false}>
                      <button
                        type="button"
                        className="flex h-7 w-full items-center gap-2 rounded-[3px] px-2 text-left text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
                        onClick={() => {
                          // A pick writes `{column}` as the field's text, one step (ADR 0111 decision 4).
                          setPicking(false);
                          api.setValue(row.key, placeholderOf(name));
                          requestAnimationFrame(() => field.current?.focus());
                        }}
                      >
                        <span className="font-mono text-xs">{placeholderOf(name)}</span>
                        <span className="min-w-0 flex-1 truncate text-xs text-[var(--panel-muted-fg)]">{sample(name)}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              ) : null}
            </span>
          ) : null}
          {secret ? (
            <span className="absolute top-[2px] right-[2px]">
              <Tooltip side="left" content={showName(secret.shown)}>
                <IconButton
                  icon={secret.shown ? EyeOff : Eye}
                  size={24}
                  data-qr-show-secret
                  aria-pressed={secret.shown}
                  aria-label={showName(secret.shown)}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={secret.onToggle}
                />
              </Tooltip>
            </span>
          ) : null}
        </div>
      )}
      {problem !== null ? (
        <ProblemLine
          id={reason}
          tier={tier}
          text={problem}
          fix={row.problemFix}
          onFix={(fix) => {
            // The fix writes the field as one step and focus stays in it.
            api.setValue(fix.key ?? row.key, fix.value);
            if (fix.key === undefined) {
              requestAnimationFrame(() => field.current?.focus());
            }
          }}
        />
      ) : null}
    </div>
  );
}
