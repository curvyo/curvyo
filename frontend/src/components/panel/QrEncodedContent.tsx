import { ChevronDown, ChevronRight, Copy, Pencil, Pilcrow } from "lucide-react";
import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { SMALL_GLYPH } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { GeneratedRow, QrContent } from "@/lib/generatedView";
import {
  BLOCK_LINES,
  blockLines,
  byteReadout,
  isOver,
  payloadRuns,
  versionLine,
} from "@/lib/qrContentView";
import { shownPayload } from "@/lib/qrSecret";
import * as raw from "@/lib/qrEditRaw";
import type { GeneratorBlockApi } from "@/hooks/useGenerators";

/** How long "Copied" stays. */
const COPIED_MS = 2000;
const BORDER = "1px solid var(--field-border)";

/**
 * The Encoded content foldout of a typed QR code (`specs/0170-qr-studio` criterion 7, UX notes
 * section 8): the exact text in the code in a read-only block with the QR version and the mode, its
 * byte count against the capacity, Show control characters, Copy, and the Edit raw switch that makes
 * the block a field. A commit is the session's: a payload the type reads back keeps the type, any
 * other makes the code Raw text in the same step (Frage 503 A, no confirm, Ctrl+Z reverses it).
 */
export function QrEncodedContent({
  row,
  content,
  api,
  editRaw,
  onEditRaw,
  showSecret,
  onReturnFocus,
}: {
  /** The `content` row: the payload, read-only while the code is a typed form. */
  row: GeneratedRow;
  content: QrContent;
  api: GeneratorBlockApi;
  editRaw: raw.EditRaw;
  onEditRaw: (next: raw.EditRaw) => void;
  /** Show of a secret is on: the password reads in clear (criterion 15). */
  showSecret: boolean;
  onReturnFocus: () => void;
}) {
  const payload = typeof row.value === "string" ? row.value : "";
  const [open, setOpen] = useState(false);
  const [controls, setControls] = useState(false);
  const [copied, setCopied] = useState<"" | "copied" | "select">("");
  const block = useRef<HTMLPreElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const typing = useRef(false);
  const skipBlur = useRef(false);
  const panel = useId();
  const reason = useId();
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  // The stored payload follows the document (undo, a field edit) while no draft is being typed.
  useEffect(() => {
    onEditRaw(raw.follow(editRaw, payload, typing.current));
    // eslint-disable-next-line react-hooks/exhaustive-deps -- follows the payload only
  }, [payload]);
  useLayoutEffect(() => {
    const element = field.current;
    if (element) {
      element.style.height = "0px";
      element.style.height = `${Math.min(BLOCK_LINES * 16 + 16, Math.max(28, element.scrollHeight))}px`;
    }
  }, [editRaw.draft, editRaw.on]);
  const commit = () => {
    typing.current = false;
    if (skipBlur.current) {
      skipBlur.current = false;
      return;
    }
    const text = raw.commitText(editRaw, payload);
    if (text !== null) {
      api.setValue("content", text);
    } else {
      api.cancelPreview();
    }
  };
  const copy = async () => {
    window.clearTimeout(timer.current);
    try {
      await navigator.clipboard.writeText(payload);
      setCopied("copied");
    } catch {
      // The clipboard refuses: the text is selected so the maker can copy it.
      const selection = window.getSelection();
      if (block.current && selection) {
        selection.selectAllChildren(block.current);
      }
      setCopied("select");
    }
    timer.current = window.setTimeout(() => setCopied(""), COPIED_MS);
  };
  const over = isOver(content.readout);
  const Chevron = open ? ChevronDown : ChevronRight;
  return (
    <div className="flex w-[244px] flex-col gap-2" data-qr-encoded>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={panel}
        aria-describedby={row.problem !== null ? reason : undefined}
        data-qr-encoded-toggle
        onClick={() => setOpen(!open)}
        className="flex h-7 w-[244px] items-center gap-1 rounded-[5px] text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
      >
        <Chevron {...SMALL_GLYPH} aria-hidden="true" />
        <span className="flex-1 text-left">Encoded content</span>
        <span
          id={reason}
          className="text-xs tabular-nums"
          style={{ color: over ? "var(--field-invalid)" : "var(--panel-muted-fg)" }}
        >
          {byteReadout(content.readout)}
        </span>
      </button>
      {open ? (
        <div id={panel} className="flex flex-col gap-2">
          <div className="flex h-7 items-center justify-between">
            <span className="text-xs text-[var(--panel-muted-fg)]">{versionLine(content.readout)}</span>
            <ToggleButton
              icon={Pilcrow}
              label="Show control characters"
              look="icon"
              pressed={controls}
              onPressedChange={setControls}
              tooltip="Show control characters"
            />
          </div>
          {editRaw.on ? (
            <textarea
              ref={field}
              data-qr-raw-editor
              aria-label="Encoded content, raw"
              value={editRaw.draft}
              rows={1}
              spellCheck={false}
              autoFocus
              onFocus={(event) => {
                // The caret goes to the end (UX notes 8.2).
                const end = event.currentTarget.value.length;
                event.currentTarget.setSelectionRange(end, end);
              }}
              onChange={(event) => {
                typing.current = true;
                // Typing changes only the draft: nothing is generated per key (review of #574).
                onEditRaw(raw.type(editRaw, event.target.value));
              }}
              onBlur={(event) => {
                // A press on the Edit raw switch drops the draft, as Escape does (criterion 7).
                if (event.relatedTarget instanceof HTMLElement && event.relatedTarget.hasAttribute("data-qr-edit-raw")) {
                  typing.current = false;
                  return;
                }
                commit();
              }}
              onKeyDown={(event) => {
                event.stopPropagation();
                if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                  event.preventDefault();
                  commit();
                  skipBlur.current = true;
                  onReturnFocus();
                } else if (event.key === "Escape") {
                  event.preventDefault();
                  typing.current = false;
                  skipBlur.current = true;
                  onEditRaw(raw.escape(editRaw, payload));
                  api.cancelPreview();
                  event.currentTarget.blur();
                }
              }}
              onKeyUp={(event) => event.stopPropagation()}
              className="box-border w-[244px] resize-none break-all rounded-[5px] bg-white px-2 py-[5px] font-mono text-xs leading-4 text-black outline-none focus:border-[var(--editor-accent)]"
              style={{ border: BORDER, minHeight: 28 }}
            />
          ) : (
            <pre
              ref={block}
              data-qr-payload
              tabIndex={0}
              aria-label="Encoded content"
              className="m-0 box-border w-[244px] overflow-x-hidden overflow-y-auto rounded-[5px] bg-[var(--tile-bg)] p-2 font-mono text-xs leading-4 whitespace-pre-wrap text-black select-text [overflow-wrap:anywhere]"
              style={{ border: BORDER, maxHeight: BLOCK_LINES * 16 + 16, minHeight: blockLines(payload) * 16 + 16 }}
            >
              {payloadRuns(shownPayload(payload, content.masked, showSecret), controls).map((run, at) => (
                <span key={at} style={run.control ? { color: "var(--panel-muted-fg)" } : undefined}>
                  {run.text}
                </span>
              ))}
            </pre>
          )}
          <div className="flex items-center justify-between">
            <ToggleButton
              icon={Pencil}
              label="Edit raw"
              pressed={editRaw.on}
              className="w-[144px]!"
              tooltip={api.view?.series && api.view.series.source !== "none" ? "Set Source to None first" : undefined}
              // While a series runs Edit raw is read-only: Raw text is not a template (`0170` criterion 61).
              extra={{ "data-qr-edit-raw": "", ...(api.view?.series && api.view.series.source !== "none" ? { "aria-disabled": "true" } : {}) }}
              onPressedChange={(on) => {
                // Turning it off drops an uncommitted draft, as Escape does; turning it on writes nothing.
                typing.current = false;
                onEditRaw(on ? raw.turnOn(payload) : raw.turnOff(payload));
                api.cancelPreview();
              }}
            />
            <Button
              icon={Copy}
              className="w-[96px]"
              data-qr-copy
              onClick={() => void copy()}
            >
              Copy
            </Button>
          </div>
          {copied !== "" ? (
            <p role="status" className="text-xs text-[var(--panel-muted-fg)]">
              {copied === "copied" ? "Copied" : "Select and copy"}
            </p>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
