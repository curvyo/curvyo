import {
  AtSign,
  Braces,
  CalendarDays,
  Check,
  CheckCheck,
  ChevronDown,
  ChevronRight,
  Coins,
  Contact,
  FileCode,
  FileInput,
  FileText,
  House,
  Landmark,
  Link,
  Mail,
  MapPin,
  MessageSquare,
  Minimize2,
  Package,
  Phone,
  Play,
  RotateCcw,
  Type,
  Wifi,
  WifiOff,
  type LucideIcon,
} from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { ChoiceRow } from "@/components/panel/GeneratorChoiceRow";
import { GeneratorTextField, ProblemLine } from "@/components/panel/GeneratorTextField";
import { QrEncodedContent } from "@/components/panel/QrEncodedContent";
import { QrEntriesRow } from "@/components/panel/QrEntriesRow";
import { Button } from "@/components/ui/button";
import { SMALL_GLYPH, PANEL_LABEL } from "@/components/ui/looks";
import { ToggleButton } from "@/components/ui/toggle-button";
import type { GeneratedRow, QrContent, RowValue } from "@/lib/generatedView";
import {
  CAPTIONS,
  PICK_KEYS,
  TOGGLE_SYMBOLS,
  byteReadout,
  compactTooltip,
  filledCount,
  fixTarget,
  formRows,
  isOver,
  moreRows,
  notKeptLine,
  rowOf,
  suggestionWords,
  typeButtonLabel,
  typeButtonSymbol,
  typeRows,
} from "@/lib/qrContentView";
import * as raw from "@/lib/qrEditRaw";
import { CALENDAR_KEYS, calendarPairs } from "@/lib/qrCalendar";
import { isCoordinateKey, pastePairs } from "@/lib/qrPaste";
import { machineZone } from "@/lib/zoneOffset";
import type { GeneratorBlockApi } from "@/hooks/useGenerators";

/** The symbols of the types by Lucide name (UX notes of `0170` section 2). */
const SYMBOLS: Record<string, LucideIcon> = {
  Type,
  Link,
  Phone,
  Mail,
  MessageSquare,
  FileCode,
  Wifi,
  Contact,
  MapPin,
  CalendarDays,
  Landmark,
  Coins,
  AtSign,
  Play,
  FileText,
  Package,
  House,
  Braces,
  CheckCheck,
};

/** The multi-line fields drawn in the monospace look (UX notes 3.1, 5.7, 5.13). */
const MONO_KEYS = new Set(["crypto_address", "json_text"]);

/** One example of the format of a required field, "Optional" for the others (UX notes section 3.1). */
const PLACEHOLDERS: Record<string, string> = {
  url_address: "https://example.com",
  phone_number: "+49 30 1234567",
  sms_number: "+49 30 1234567",
  email_to: "name@example.com",
  email_cc: "Optional",
  email_bcc: "Optional",
  email_subject: "Optional",
  contact_organisation: "Optional",
  contact_title: "Optional",
  contact_birthday: "1980-05-17",
  contact_photo: "https://example.com/photo.jpg",
  location_lat: "52.52",
  location_lon: "13.405",
  location_label: "Optional",
  calendar_start_date: "2026-12-24",
  calendar_start_time: "17:00",
  calendar_end_date: "Optional",
  calendar_end_time: "Optional",
  calendar_location: "Optional",
  calendar_url: "Optional",
  payment_bic: "Optional",
  payment_amount: "Optional",
  payment_purpose: "Optional",
  payment_info: "Optional",
  crypto_amount: "Optional",
  crypto_label: "Optional",
  crypto_message: "Optional",
  social_profile: "Name or profile link",
  media_url: "https://example.com/watch",
  file_url: "https://example.com/file.pdf",
  file_label: "Layer name, not in the code",
  product_url: "https://example.com",
  product_gtin: "4006381333931",
  product_lot: "Optional",
  product_serial: "Optional",
  product_expiry: "Optional",
  smart_home_address: "https://example.com/hook",
};


const TYPE_BUTTON =
  "flex h-7 w-[176px] items-center gap-1 rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] px-2 text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9 [&>svg:last-child]:ml-auto";

/** The muted line under a field that is itself the content: "47 / 2331 bytes at M" (UX notes 8.1). */
function ReadoutLine({ content }: { content: QrContent }) {
  const over = isOver(content.readout);
  return (
    <p
      data-qr-readout
      className="text-xs tabular-nums"
      style={{ color: over ? "var(--field-invalid)" : "var(--panel-muted-fg)" }}
    >
      {byteReadout(content.readout)}
    </p>
  );
}

/** One row of a typed form, drawn by its kind: an entry list, a choice, a switch or a text field. */
function QrFormRow({
  row,
  api,
  onReturnFocus,
  showSecret,
  onShowSecret,
}: {
  row: GeneratedRow;
  api: GeneratorBlockApi;
  onReturnFocus: () => void;
  showSecret: boolean;
  onShowSecret: () => void;
}) {
  const caption = CAPTIONS[row.key];
  const body = (() => {
    switch (row.kind.kind) {
      case "entries":
        return <QrEntriesRow row={row} api={api} onReturnFocus={onReturnFocus} />;
      case "choice":
        return (
          <>
            {PICK_KEYS.has(row.key) ? (
              <PickRow row={row} api={api} />
            ) : (
              <ChoiceRow row={row} api={api} onReturnFocus={onReturnFocus} />
            )}
            {row.problem !== null ? <ProblemLine id={`${row.key}-problem`} tier={row.problemTier ?? "error"} text={row.problem} /> : null}
          </>
        );
      case "switch":
        return (
          <ToggleButton
            icon={SYMBOLS[TOGGLE_SYMBOLS[row.key]] ?? WifiOff}
            label={row.label}
            pressed={row.value === true}
            onPressedChange={(on) => api.setValue(row.key, on)}
            onReturnFocus={onReturnFocus}
          />
        );
      case "text":
        return (
          <>
            <GeneratorTextField
              row={row}
              api={api}
              onReturnFocus={onReturnFocus}
              multiline={row.kind.multiline}
              mono={MONO_KEYS.has(row.key)}
              placeholder={row.usedText !== null ? row.usedText : row.kind.multiline ? undefined : PLACEHOLDERS[row.key]}
              derived={row.usedText !== null}
              secret={row.kind.input === "secret" ? { shown: showSecret, onToggle: onShowSecret } : undefined}
              onPasteText={
                isCoordinateKey(row.key)
                  ? (text) => {
                      // A pasted position fills both coordinate fields in one step (criterion 29).
                      const pairs = pastePairs(text, api.parseCoordinates);
                      if (!pairs) {
                        return false;
                      }
                      api.setValues(pairs);
                      return true;
                    }
                  : undefined
              }
            />
            {row.key === "contact_formatted" && row.value !== "" ? (
              <button
                type="button"
                data-qr-reset-automatic
                onClick={() => api.setValue(row.key, "")}
                className="flex w-fit items-center gap-1 rounded-[2px] text-xs text-[var(--editor-accent)] outline-none hover:underline focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)]"
              >
                <RotateCcw {...SMALL_GLYPH} aria-hidden="true" />
                Reset to automatic
              </button>
            ) : null}
          </>
        );
      default:
        return null;
    }
  })();
  return (
    <div className="flex flex-col gap-1" data-qr-row={row.key}>
      {caption ? <span className="text-xs text-[var(--panel-muted-fg)]">{caption}</span> : null}
      {body}
    </div>
  );
}

/** A choice drawn as a labelled pick list: the Map of a map link (UX notes 7), the Platform of a profile (5.9). */
function PickRow({ row, api }: { row: GeneratedRow; api: GeneratorBlockApi }) {
  if (row.kind.kind !== "choice") {
    return null;
  }
  const current = row.kind.options.find((option) => option.id === row.value);
  return (
    <div className="flex w-[244px] flex-wrap items-center gap-x-2">
      <span className={PANEL_LABEL}>{row.label}</span>
      <InlinePickList
        name={`qr-${row.key}`}
        label={current?.label ?? row.kind.options[0].label}
        ariaLabel={`${row.label}, ${current?.label ?? row.kind.options[0].label}`}
        className={TYPE_BUTTON}
        listClassName="mt-1 w-[244px] basis-full rounded-[5px] p-1"
        rows={row.kind.options.map((option) => ({
          id: option.id,
          name: option.label,
          detail: option.detail ?? "",
          selected: option.id === row.value,
        }))}
        onPick={(id) => api.setValue(row.key, id)}
      />
    </div>
  );
}

/**
 * Import into the form (criterion 24): for a Raw text that is a vCard. A card whose lines all have a
 * place becomes a Contact in one step; otherwise nothing converts and the property names that cannot
 * be placed are listed, with one button that keeps the raw text.
 */
function QrImport({
  offer,
  api,
}: {
  offer: NonNullable<QrContent["import"]>;
  api: GeneratorBlockApi;
}) {
  const [listing, setListing] = useState(false);
  if (listing && offer.not_kept.length > 0) {
    return (
      <div className="flex w-[244px] flex-col gap-2" data-qr-import-list>
        <p role="status" className="text-xs text-[var(--toolbar-icon)]">
          {notKeptLine(offer.not_kept)}
        </p>
        <Button icon={Check} autoFocus onClick={() => setListing(false)} className="w-[244px]">
          Keep raw text
        </Button>
      </div>
    );
  }
  return (
    <Button
      icon={FileInput}
      data-qr-import
      onClick={() => {
        if (offer.not_kept.length > 0) {
          setListing(true);
        } else {
          api.setValues(offer.values);
        }
      }}
      className="w-[244px]"
    >
      Import into the form
    </Button>
  );
}

/**
 * The Content group of a QR code (`specs/0170-qr-studio` slices 1 and 2, UX notes sections 2 to 9):
 * the Type pick, the form of the type, More fields and the Encoded content. A code
 * stored before the types, or whose bytes no type reads, is Raw text: its one field is the content.
 * Every decision (what a type reads, what a field means, when a code becomes Raw text) is Rust's.
 */
export function QrContentGroup({
  rows,
  content,
  api,
  onReturnFocus,
}: {
  rows: GeneratedRow[];
  content: QrContent;
  api: GeneratorBlockApi;
  onReturnFocus: () => void;
}) {
  const typeRow = rowOf(rows, "content_type");
  const payloadRow = rowOf(rows, "content");
  const rawRow = rowOf(rows, "content_raw");
  const isRaw = rawRow?.value === true;
  const current = typeof typeRow?.value === "string" ? typeRow.value : "text";
  const payload = typeof payloadRow?.value === "string" ? payloadRow.value : "";
  const [editRaw, setEditRaw] = useState<raw.EditRaw>(raw.off(payload));
  const [moreOpen, setMoreOpen] = useState(false);
  // Show governs the password field and the Encoded content together; it is view state, off again
  // when the code holds no secret (UX notes 3.4).
  const [showSecret, setShowSecret] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const focusAfterPick = useRef(false);
  const help = useId();
  const more = useId();
  // The first field of the new form takes focus after a pick (UX notes section 2).
  useEffect(() => {
    if (focusAfterPick.current) {
      focusAfterPick.current = false;
      container.current?.querySelector<HTMLElement>("[data-qr-field]")?.focus();
    }
  }, [current, isRaw]);
  // A Raw text code has no Edit raw: its field is the content.
  useEffect(() => {
    if (isRaw && editRaw.on) {
      setEditRaw(raw.off(payload));
    }
  }, [isRaw, editRaw.on, payload]);
  if (!typeRow || typeRow.kind.kind !== "choice" || !payloadRow) {
    return null;
  }
  const options = typeRow.kind.options;
  const label = typeButtonLabel(options, current, isRaw);
  const Symbol = SYMBOLS[typeButtonSymbol(current, isRaw)] ?? Type;
  const pickRows = typeRows(options).map((row) => ({
    id: row.id,
    name: row.name,
    detail: row.detail,
    group: row.group,
    icon: SYMBOLS[row.symbol],
    selected: !isRaw && row.id === current,
  }));
  const suggestion = isRaw ? suggestionWords(content.suggestion) : null;
  const form = formRows(rows);
  const extra = moreRows(rows);
  const typed = !isRaw;
  const isText = current === "text";
  const showForm = typed && !editRaw.on;
  const secretShown = showSecret && content.sensitive;
  // The Calendar form writes the zone's offsets with the field that was edited, in one step.
  const state = Object.fromEntries(rows.map((row) => [row.key, row.value]));
  const formApi: GeneratorBlockApi =
    typed && current === "calendar"
      ? {
          ...api,
          setValue: (key, value) =>
            CALENDAR_KEYS.has(key)
              ? api.setValues(calendarPairs(key, value as RowValue, state, api.normaliseCalendar, machineZone()))
              : api.setValue(key, value),
        }
      : api;
  const formRow = (row: GeneratedRow) => (
    <QrFormRow
      key={row.key}
      row={row}
      api={formApi}
      onReturnFocus={onReturnFocus}
      showSecret={secretShown}
      onShowSecret={() => setShowSecret(!secretShown)}
    />
  );
  return (
    <section className="flex flex-col gap-2" ref={container} data-qr-content aria-label="Content">
      <div className="flex w-[244px] flex-wrap items-center gap-x-2">
        <span className={PANEL_LABEL}>Type</span>
        <InlinePickList
          name="qr-content-type"
          icon={Symbol}
          label={label}
          ariaLabel={`Content type, ${label}`}
          className={TYPE_BUTTON}
          listClassName="mt-1 max-h-[272px] w-[244px] basis-full overflow-y-auto rounded-[5px] p-1"
          rows={pickRows}
          onPick={(id) => {
            focusAfterPick.current = true;
            api.setValue("content_type", id);
          }}
        />
      </div>
      {showForm ? (
        <>
          {form.map(formRow)}
          {current === "json" && content.compact ? (
            <Button
              icon={Minimize2}
              data-qr-compact
              tooltip={compactTooltip(content.compact.saved)}
              onClick={() => api.setValue("json_text", content.compact?.text ?? "")}
              className="w-[244px]"
            >
              Compact
            </Button>
          ) : null}
          {current === "media" && content.provider ? (
            <p data-qr-provider className="w-[244px] text-xs text-[var(--panel-muted-fg)]">
              {content.provider} link
            </p>
          ) : null}
          {extra.length > 0 ? (
            <div className="flex flex-col gap-2">
              <button
                type="button"
                aria-expanded={moreOpen}
                aria-controls={more}
                data-qr-more
                onClick={() => setMoreOpen(!moreOpen)}
                className="flex h-7 w-[244px] items-center gap-1 rounded-[5px] text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9"
              >
                {moreOpen ? <ChevronDown {...SMALL_GLYPH} aria-hidden="true" /> : <ChevronRight {...SMALL_GLYPH} aria-hidden="true" />}
                <span className="flex-1 text-left">More fields</span>
                <span className="text-xs text-[var(--panel-muted-fg)]">{filledCount(extra)}</span>
              </button>
              <div id={more} className="flex flex-col gap-2">
                {moreOpen ? extra.map(formRow) : null}
              </div>
            </div>
          ) : null}
        </>
      ) : null}
      {isRaw ? (
        <GeneratorTextField
          row={payloadRow}
          api={api}
          onReturnFocus={onReturnFocus}
          multiline
          ariaLabel="QR code content"
          hideCaption
        />
      ) : null}
      {isRaw && content.import ? <QrImport offer={content.import} api={api} /> : null}
      {/* The capacity error and the readout belong to the symbol, not to one field. */}
      {typed && payloadRow.problem !== null ? (
        <ProblemLine
          id={`${help}-capacity`}
          tier={payloadRow.problemTier ?? "error"}
          text={payloadRow.problem}
          fix={payloadRow.problemFix}
          onFix={(fix) => api.setValue(fixTarget(fix, payloadRow.key), fix.value)}
        />
      ) : null}
      {(isRaw || isText) && !editRaw.on ? <ReadoutLine content={content} /> : null}
      {suggestion ? (
        <ProblemLine
          id={`${help}-suggestion`}
          tier="info"
          text={suggestion.line}
          fix={suggestion.button ? { label: suggestion.button, value: payload } : null}
          onFix={() => {
            // The type and the address in one step: the URL form takes the bytes as typed.
            api.setValues([
              ["content_type", "url"],
              ["url_address", payload],
            ]);
          }}
        />
      ) : null}
      {typed && !isText ? (
        <QrEncodedContent
          row={payloadRow}
          content={content}
          api={api}
          editRaw={editRaw}
          onEditRaw={(next) => {
            // Edit raw turns Show on: the maker edits the real text (criterion 15).
            if (next.on && !editRaw.on) {
              setShowSecret(true);
            }
            setEditRaw(next);
          }}
          showSecret={secretShown}
          onReturnFocus={onReturnFocus}
        />
      ) : null}
    </section>
  );
}
