import { Plus, Trash2 } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";

import { InlinePickList } from "@/components/InlinePickList";
import { ProblemLine } from "@/components/panel/GeneratorTextField";
import { IconButton } from "@/components/ui/icon-button";
import { Tooltip } from "@/components/ui/tooltip";
import { useDraftField } from "@/hooks/useDraftField";
import type { GeneratorBlockApi } from "@/hooks/useGenerators";
import { fieldLabelWidth } from "@/lib/fieldLabelWidth";
import type { GeneratedEntry, GeneratedRow } from "@/lib/generatedView";
import { inputTraits } from "@/lib/qrContentView";
import * as entries from "@/lib/qrEntries";

const BORDER = "1px solid color-mix(in srgb, var(--toolbar-icon) 60%, transparent)";
const PICK_BUTTON =
  "flex h-7 w-[72px] shrink-0 items-center gap-1 rounded-[5px] border border-[color-mix(in_srgb,var(--toolbar-icon)_60%,transparent)] px-2 text-sm text-[var(--toolbar-icon)] outline-none hover:bg-[var(--editor-accent-hover)] focus-visible:ring-2 focus-visible:ring-[var(--editor-accent)] pointer-coarse:h-9 [&>svg:last-child]:ml-auto";

/** One text field of an entry: a one-line field, the label inside when it has room for it. */
function EntryInput({
  value,
  width,
  label,
  insideLabel,
  ariaLabel,
  hint,
  placeholder,
  focusKey,
  invalid,
  onCommit,
  onReturnFocus,
}: {
  value: string;
  width: number;
  label: string;
  insideLabel: boolean;
  ariaLabel: string;
  hint: Parameters<typeof inputTraits>[0];
  placeholder?: string;
  focusKey: string;
  invalid: boolean;
  onCommit: (text: string) => void;
  onReturnFocus: () => void;
}) {
  // A local draft: typing writes nothing per key; blur, Enter and a pause commit one step.
  const { draft, type, finish, revert } = useDraftField(value, onCommit);
  const traits = inputTraits(hint);
  const inset = insideLabel ? Math.ceil(6 + fieldLabelWidth(label) + 8) : 8;
  return (
    <div className="relative h-7 shrink-0" style={{ width }}>
      {insideLabel ? (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute top-0 left-[6px] flex h-7 items-center text-xs text-[var(--panel-muted-fg)]"
        >
          {label}
        </span>
      ) : null}
      <input
        type="text"
        data-qr-entry-field={focusKey}
        aria-label={ariaLabel}
        aria-invalid={invalid}
        value={draft}
        placeholder={placeholder}
        spellCheck={false}
        autoComplete="off"
        inputMode={traits.inputMode}
        onFocus={(event) => {
          if (event.currentTarget.matches(":focus-visible")) {
            event.currentTarget.select();
          }
        }}
        onChange={(event) => type(event.target.value)}
        onBlur={finish}
        onKeyUp={(event) => event.stopPropagation()}
        onKeyDown={(event) => {
          // Every key typed here stays here (tool letters, Delete and undo never reach the canvas).
          event.stopPropagation();
          if (event.key === "Enter") {
            event.preventDefault();
            finish();
            onReturnFocus();
          } else if (event.key === "Escape") {
            event.preventDefault();
            revert();
            event.currentTarget.blur();
          }
        }}
        className="box-border h-7 w-full rounded-[5px] bg-white pr-2 text-sm text-black outline-none focus:border-[var(--editor-accent)]"
        style={{ border: invalid ? "2px solid var(--field-invalid)" : BORDER, paddingLeft: inset }}
      />
    </div>
  );
}

/** The part's noun in the singular, lower case ("phone"). */
function noun(part: string): string {
  return entries.addName(part).slice(4);
}

/**
 * A repeated part of a form (`specs/0170-qr-studio` UX notes 6.2, ADR 0108 decision 4): the phones of
 * a card. Add is view state: an empty entry is drawn but never stored; the first commit with text in it
 * writes the list, one undo step named by the part. Remove acts at once. There is no reordering: the
 * first entry is the preferred one. Which entries encode and what is valid is Rust's.
 */
export function QrEntriesRow({
  row,
  api,
  onReturnFocus,
}: {
  row: GeneratedRow;
  api: GeneratorBlockApi;
  onReturnFocus: () => void;
}) {
  const [blanks, setBlanks] = useState<entries.Blank[]>([]);
  const focus = useRef<number | "add" | null>(null);
  const part = useRef<HTMLDivElement>(null);
  const reason = useId();
  const kind = row.kind.kind === "entries" ? row.kind : null;
  const stored = Array.isArray(row.value) ? row.value : [];
  const kinds = kind?.kinds ?? [];
  const shown = entries.shownEntries(stored, blanks, kinds);
  // Focus follows an Add or a Remove once the new entries are drawn.
  useEffect(() => {
    const target = focus.current;
    if (target === null) {
      return;
    }
    focus.current = null;
    const root = part.current;
    if (target === "add") {
      root?.querySelector<HTMLElement>("[data-qr-entry-add]")?.focus();
    } else {
      root?.querySelector<HTMLElement>(`[data-qr-entry-field="${row.key}-${target}-0"]`)?.focus();
    }
  });
  if (!kind) {
    return null;
  }
  const single = kind.fields.length === 1;
  const write = (next: GeneratedEntry[]) => {
    api.setValue(row.key, entries.toWrite(next));
  };
  const commitField = (at: number, field: string, text: string) => {
    const next = entries.patched(shown.entries, at, { [field]: text });
    // The blank that got text is stored now; the other blanks stay.
    setBlanks(blanks.filter((_, index) => stored.length + index !== at));
    write(next);
  };
  const setKind = (at: number, id: string) => {
    if (at < stored.length) {
      write(entries.patched(shown.entries, at, { type: id }));
    } else {
      setBlanks(shown.entries.slice(stored.length).map((entry, index) => (stored.length + index === at ? { type: id } : { type: entry.type })));
    }
  };
  const remove = (at: number) => {
    focus.current = entries.focusAfterRemove(at, shown.entries.length - 1);
    if (at < stored.length) {
      write(entries.without(shown.entries, at));
    } else {
      setBlanks(blanks.filter((_, index) => stored.length + index !== at));
    }
  };
  const add = () => {
    const next = entries.afterAdd(stored, blanks, kinds, kind.max);
    setBlanks(next);
    focus.current = shown.entries.length;
  };
  const onlyBlank = shown.entries.length === 1 && stored.length === 0;
  return (
    <div role="group" aria-label={row.label} ref={part} data-qr-entries={row.key} className="flex w-[244px] flex-col gap-1">
      <div className="flex h-6 items-center justify-between">
        <span className="text-xs text-[var(--panel-muted-fg)]">{row.label}</span>
        {entries.canAdd(shown.entries.length, kind.max) ? (
          <Tooltip side="left" content={entries.addName(row.label)}>
            <IconButton
              icon={Plus}
              size={24}
              data-qr-entry-add
              aria-label={entries.addName(row.label)}
              onClick={add}
            />
          </Tooltip>
        ) : null}
      </div>
      {shown.entries.map((entry, at) => {
        const name = (field?: string) => entries.entryName(row.label, at, field);
        const pick =
          kinds.length > 0 ? (
            <InlinePickList
              name={`${row.key}-${at}-type`}
              label={kinds.find((option) => option.id === entry.type)?.label ?? kinds[0].label}
              ariaLabel={`${name()} type, ${kinds.find((option) => option.id === entry.type)?.label ?? kinds[0].label}`}
              className={PICK_BUTTON}
              listClassName="mt-1 max-h-[272px] w-[244px] basis-full overflow-y-auto rounded-[5px] p-1"
              rows={kinds.map((option) => ({
                id: option.id,
                name: option.label,
                detail: "",
                selected: option.id === (entry.type ?? kinds[0].id),
              }))}
              onPick={(id) => setKind(at, id)}
            />
          ) : null;
        const removeButton =
          onlyBlank ? null : (
            <Tooltip side="left" content={`Remove ${noun(row.label)} ${at + 1}`}>
              <IconButton
                icon={Trash2}
                size={24}
                aria-label={`Remove ${noun(row.label)} ${at + 1}`}
                onClick={() => remove(at)}
              />
            </Tooltip>
          );
        const input = (field: (typeof kind.fields)[number], width: number, inside: boolean, index: number) => (
          <EntryInput
            key={field.key}
            value={entry[field.key] ?? ""}
            width={width}
            label={field.label}
            insideLabel={inside}
            ariaLabel={name(single ? undefined : field.label)}
            hint={field.input}
            focusKey={`${row.key}-${at}-${index}`}
            invalid={row.problem !== null && row.problemTier === "error"}
            onCommit={(text) => commitField(at, field.key, text)}
            onReturnFocus={onReturnFocus}
          />
        );
        if (single) {
          const [field] = kind.fields;
          const width = kinds.length > 0 ? 140 : 212;
          return (
            <div key={at} className="flex w-[244px] flex-wrap items-center gap-1">
              {pick}
              {input(field, width, false, 0)}
              {removeButton}
            </div>
          );
        }
        // A part of several fields (an address): the head row, then one field per row, the last two
        // (postal code and country) sharing a row.
        const [postal, country] = [kind.fields[kind.fields.length - 2], kind.fields[kind.fields.length - 1]];
        const lone = kind.fields.slice(0, -2);
        return (
          <div key={at} className="flex w-[244px] flex-col gap-1">
            <div className="flex w-[244px] flex-wrap items-center gap-1">
              {pick}
              <span className="flex-1 text-xs text-[var(--panel-muted-fg)]">{name()}</span>
              {removeButton}
            </div>
            {lone.map((field, index) => input(field, 244, true, index))}
            <div className="flex w-[244px] gap-1">
              {input(postal, 96, true, lone.length)}
              {input(country, 144, true, lone.length + 1)}
            </div>
          </div>
        );
      })}
      {row.problem !== null ? (
        <ProblemLine id={reason} tier={row.problemTier ?? "error"} text={row.problem} />
      ) : null}
    </div>
  );
}
