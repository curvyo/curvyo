import { type ReactNode, useEffect, useId, useRef, useState, useSyncExternalStore } from "react";

import { Tooltip } from "@/components/ui/tooltip";
import type { FileCommandName, InlineCheck, ProjectApi } from "@/hooks/useProject";
import { RecoveryBlock } from "@/components/panel/RecoveryBlock";
import type { RecoveryApi } from "@/hooks/useRecovery";
import { TEMPLATE_NAME } from "@/lib/guideText";
import { licencesOpen, subscribeLicences, toggleLicences } from "@/lib/licences";
import { TEXT_LINK_CLASS } from "@/components/ui/looks";

/** The name of the Import SVG… button and its tooltip (UX notes: the control's name only). */
import { checkSentence, projectName, projectStatus } from "@/lib/projectText";
import { viewOnlySaveTooltip } from "@/lib/viewOnly";
import { useViewOnly } from "@/lib/viewOnlyStore";
import { Button } from "@/components/ui/button";
import { GLYPH, buttonClass } from "@/components/ui/looks";
import { type JobCheck, JOB_CHECK_SENTENCE } from "@/hooks/useJobCheck";
import { Download, Eraser, FilePlus, LoaderCircle, FolderOpen, LayoutTemplate, type LucideIcon, Power, Save, SaveAll, X } from "lucide-react";
import { AlertLine } from "@/components/ui/notice";
import { cloud_list_text, devices_in_sync_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** Discard ignores presses for this long after the check appears (a double-click on the button
 * that raised it cannot confirm). */
const DISCARD_ARM_MS = 400;


interface FileTabProps {
  project: ProjectApi;
  /** The desktop build: it has Save as, Quit and the file's path; the browser build downloads. */
  desktop: boolean;
  /** The application's version for the last line. */
  version: string;
  /** The tooltip of a button: its words and the chord this build has for it. */
  tooltipFor: (command: FileCommandName) => string;
  /** After a mouse press the keyboard goes back to the canvas. */
  onReturnFocus: () => void;
  /** Export SVG… and its switches (`specs/0024-svg-import-export` criterion 147), its own section
   * below the button block; the panel passes `ExportSvgSection`. */
  exportSvg?: ReactNode;
  /** The Recent documents section (`specs/39n4-recent-documents`), directly below the buttons;
   * the desktop build only. */
  recent?: ReactNode;
  /** The Credits block (`specs/0138` criterion 4), 12 px below the export options. */
  credits?: ReactNode;
  /** The Preferences group (`specs/0175-editing-basics` UX notes §4), directly before Extensions. */
  preferences?: ReactNode;
  /** The Extensions group (`specs/0093` UX notes §7), at the end of the tab. */
  extensions?: ReactNode;
  /** The Workspace section (`specs/0095-workspace` `ux-notes.md` section 1), appended below Export
   * SVG and above Quit; the desktop build only. */
  workspace?: ReactNode;
  /** The cloud sections (`specs/yccg-cloud` c1 `ux-notes.md` 18), one per cloud, directly below
   * the Workspace section; absent without a cloud (criterion 62). */
  cloud?: ReactNode;
  /** "Download a copy" in the slot beside Save while a cloud document is open in the browser
   * (`specs/yccg-cloud` criterion 51); absent otherwise. */
  downloadCopy?: () => void;
  /** Diagnostics at the end of the tab, above the version (`specs/0158-pen-display` slice 0: the
   * Pen probe's button). */
  diagnostics?: ReactNode;
  /** The copies a crash left (`specs/0136-autosave-and-restore` criterion 4): a block above the
   * project block while any waits. */
  recovery?: RecoveryApi;
}

/** What the buttons need besides the project. */
type ButtonProps = Pick<FileTabProps, "project" | "desktop" | "tooltipFor" | "onReturnFocus" | "downloadCopy">;

/**
 * The File tab (`specs/0051-sidebar-and-no-menu/` criteria 15, 16, 24 to 26): the project block,
 * the file actions as buttons, Quit on the desktop and the application's version. A replacing
 * action on a project with unsaved changes swaps the six buttons for the inline check, in
 * place and at the same height, so nothing below moves. No popup, no menu, no dialog of its own.
 */
export function FileTab({
  project,
  desktop,
  version,
  tooltipFor,
  onReturnFocus,
  recent,
  exportSvg,
  credits,
  preferences,
  extensions,
  workspace,
  cloud,
  downloadCopy,
  recovery,
  diagnostics,
}: FileTabProps) {
  const { info, dirty, inSync, check } = project;
  const viewOnly = useViewOnly() !== null;
  const buttonProps = { project, desktop, tooltipFor, onReturnFocus, downloadCopy };
  return (
    <div className="flex flex-col">
      {recovery ? <RecoveryBlock recovery={recovery} onReturnFocus={onReturnFocus} /> : null}
      <ProjectBlock
        fileName={info.fileName}
        path={info.path}
        dirty={dirty}
        inSync={inSync ? devices_in_sync_text() : ""}
        missing={info.missing ?? false}
        deleted={info.deletedStatus ?? ""}
        viewOnly={viewOnly}
        desktop={desktop}
        failure={recovery?.failure ?? null}
      />
      <div className="mt-3 h-[100px]">
        {check ? (
          <UnsavedCheck key={check.id} check={check} fileName={info.fileName} project={project} />
        ) : project.jobCheck ? (
          <JobRunningCheck key={project.jobCheck.id} check={project.jobCheck} project={project} />
        ) : (
          <Buttons {...buttonProps} />
        )}
      </div>
      {recent}
      {exportSvg}
      {credits}
      {workspace}
      {cloud}
      {desktop ? (
        <>
          <div
            aria-hidden
            className="my-4 h-px"
            style={{ background: "color-mix(in srgb, var(--toolbar-icon) 25%, transparent)" }}
          />
          <CommandButton command="quit" label="Quit" icon={Power} {...buttonProps} />
        </>
      ) : null}
      {preferences}
      {extensions}
      {diagnostics}
      <p className={`${desktop ? "mt-3" : "mt-4"} flex items-baseline justify-between text-xs text-[var(--panel-muted-fg)]`}>
        {`Curvyo ${version}`}
        <LicencesOpener />
      </p>
    </div>
  );
}

/** The Licences opener (`specs/0160` UX 24.2): a text button that toggles the side pane. */
function LicencesOpener() {
  const open = useSyncExternalStore(subscribeLicences, licencesOpen, licencesOpen);
  return (
    <button type="button" data-licences-opener="" aria-pressed={open} className={`${TEXT_LINK_CLASS} text-xs`} onClick={toggleLicences}>
      Licences
    </button>
  );
}

function ProjectBlock({
  fileName,
  path,
  dirty,
  inSync,
  missing,
  deleted,
  viewOnly,
  desktop,
  failure,
}: {
  viewOnly: boolean;
  failure: string | null;
  fileName: string | null;
  path: string | null;
  dirty: boolean;
  /** "In sync" for a cloud document the room has every edit of, else empty (18.14). */
  inSync: string;
  missing: boolean;
  deleted: string;
  desktop: boolean;
}) {
  const name = (
    <p className="truncate text-sm text-[var(--toolbar-icon)]">{projectName(fileName)}</p>
  );
  return (
    <div className="min-w-0">
      {desktop && path !== null ? (
        <Tooltip side="left" content={path}>
          {name}
        </Tooltip>
      ) : (
        name
      )}
      <p className="text-xs text-[var(--panel-muted-fg)]">{projectStatus(fileName, dirty, missing, deleted, viewOnly, inSync)}</p>
      {failure ? (
        // The failed write of the recovery copy (`specs/0136` criterion 13), until the next success.
        <AlertLine>
          {failure}
        </AlertLine>
      ) : null}
    </div>
  );
}

/** The buttons: New and Open, Save and Save as, Close and Template. The browser build has no Save
 * as. */
function Buttons(props: ButtonProps) {
  const { desktop, downloadCopy, onReturnFocus } = props;
  const button = (command: FileCommandName, label: string, icon: LucideIcon) => (
    <CommandButton command={command} label={label} icon={icon} {...props} />
  );
  return (
    <div className="flex flex-col gap-2">
      <div className="flex gap-2">
        {button("new", "New", FilePlus)}
        {button("open", "Open…", FolderOpen)}
      </div>
      <div className="flex gap-2">
        {button("save", "Save", Save)}
        {desktop ? button("save-as", "Save as…", SaveAll) : downloadCopy ? <DownloadCopyButton download={downloadCopy} onReturnFocus={onReturnFocus} /> : null}
      </div>
      <div className="flex gap-2">
        {button("close", "Close", X)}
        <TemplateButton {...props} />
      </div>
    </div>
  );
}

/** Download a copy (`specs/yccg-cloud` criterion 51): never dimmed; the open document and its dirty
 * state stay as they are. */
function DownloadCopyButton({ download, onReturnFocus }: { download: () => void; onReturnFocus: () => void }) {
  return (
    <Tooltip side="left" content={cloud_list_text("download-copy")}>
      <Button
        icon={Download}
        data-file-command="download-copy"
        aria-label={cloud_list_text("download-copy")}
        onClick={(event) => {
          download();
          if (event.detail > 0) {
            onReturnFocus();
          }
        }}
        // The tooltip says the accessible name again: it is not also the description, so the
        // name is read once (c1 UX pass 3, N11).
        aria-describedby={undefined}
        // The column's width, as Save and Open…: the short label fits, the tooltip and the
        // accessible name say the whole act (ux-notes 18.6; c1 UX pass 3, N11).
        className="w-[118px] min-w-[118px] overflow-hidden"
      >
        <span className="truncate">{cloud_list_text("download-label")}</span>
      </Button>
    </Tooltip>
  );
}

/** The Template button (`specs/0046-document-shapes` criterion 19): beside Close, an outline text
 * button like its neighbours. Its tooltip is its name; it has no chord. */
function TemplateButton({ project, onReturnFocus }: ButtonProps) {
  return (
    <Tooltip side="left" content={TEMPLATE_NAME}>
      <Button icon={LayoutTemplate}
        data-file-command="template"
        onClick={(event) => {
          project.loadTemplate();
          if (event.detail > 0) {
            onReturnFocus();
          }
        }} className="min-w-[118px]"
      >
        {TEMPLATE_NAME}
      </Button>
    </Tooltip>
  );
}

function CommandButton({
  command,
  label,
  icon,
  project,
  tooltipFor,
  onReturnFocus,
}: ButtonProps & { command: FileCommandName; label: string; icon: LucideIcon }) {
  // Save and Save as stay in place, dimmed and in the Tab order, with the reason in the tooltip
  // (UX notes "view only and refusal" §3).
  const off = useViewOnly() !== null && (command === "save" || command === "save-as");
  return (
    <Tooltip side="left" content={off ? viewOnlySaveTooltip(tooltipFor(command)) : tooltipFor(command)}>
      <Button
        icon={icon}
        data-file-command={command}
        aria-disabled={off ? true : undefined}
        onClick={(event) => {
          project.press(command);
          // `detail` is 0 for keyboard activation, 1 or more for a click. A check that this press
          // raises takes the focus itself.
          if (event.detail > 0) {
            onReturnFocus();
          }
        }}
        className={off ? "min-w-[118px] opacity-40" : "min-w-[118px]"}
      >
        {label}
      </Button>
    </Tooltip>
  );
}

/** The close check of a running job (`specs/0169` UX notes section 10): the connector program runs
 * on in every answer; Cancel keeps the app open. */
function JobRunningCheck({ check, project }: { check: JobCheck; project: ProjectApi }) {
  const cancel = useRef<HTMLButtonElement>(null);
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    cancel.current?.focus();
    const timer = window.setTimeout(() => setArmed(true), DISCARD_ARM_MS);
    return () => window.clearTimeout(timer);
  }, []);
  const sentenceId = useId();
  const small = "text-xs";
  return (
    <div
      role="group"
      aria-label={JOB_CHECK_SENTENCE}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          project.cancelJobCheck();
        }
      }}
    >
      <p id={sentenceId} className="text-xs text-[var(--toolbar-icon)]">
        {JOB_CHECK_SENTENCE}
      </p>
      {check.failure ? (
        <p role="alert" className="mt-1 text-xs text-[var(--destructive)]">
          {check.failure}
        </p>
      ) : null}
      <div className="mt-2 flex gap-2">
        <button
          ref={cancel}
          type="button"
          aria-describedby={sentenceId}
          className={buttonClass("secondary", "bar", `w-16 justify-center ${small}`)}
          onClick={project.cancelJobCheck}
        >
          Cancel
        </button>
        <button
          type="button"
          aria-disabled={!armed || check.stopping}
          aria-busy={check.stopping || undefined}
          className={buttonClass("destructive", "bar", `w-[72px] justify-center ${small}`)}
          onClick={() => {
            if (armed && !check.stopping) project.stopJob();
          }}
        >
          {check.stopping ? <LoaderCircle {...GLYPH} aria-hidden className="motion-safe:animate-spin" /> : "Stop job"}
        </button>
        <button
          type="button"
          className={buttonClass("primary", "bar", `w-[92px] justify-center ${small}`)}
          onClick={project.keepRunning}
        >
          Keep running
        </button>
      </div>
    </div>
  );
}

/** The inline confirm, three-button variant: the sentence and Cancel, Discard and Save. */
function UnsavedCheck({
  check,
  fileName,
  project,
}: {
  check: InlineCheck;
  fileName: string | null;
  project: ProjectApi;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  const [armed, setArmed] = useState(false);
  useEffect(() => {
    cancel.current?.focus();
    const timer = window.setTimeout(() => setArmed(true), DISCARD_ARM_MS);
    return () => window.clearTimeout(timer);
  }, []);
  const sentence = checkSentence(fileName, check.kind, check.subject);
  const sentenceId = useId();
  return (
    <div
      role="group"
      aria-label={sentence}
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          // Escape closes the block first; the panel's own Escape (focus to the canvas) waits for
          // the next press.
          event.preventDefault();
          event.stopPropagation();
          project.cancel();
        }
      }}
    >
      <p id={sentenceId} className="text-xs text-[var(--toolbar-icon)]">
        {sentence}
      </p>
      <div className="mt-2 flex gap-2">
        <Button icon={X} size="bar"
          ref={cancel}
          aria-describedby={sentenceId}
          onClick={project.cancel}
        >
          Cancel
        </Button>
        <Button variant="destructive" icon={Eraser} size="bar"
          aria-disabled={!armed}
          onClick={() => {
            if (armed) {
              project.discard();
            }
          }}
        >
          Discard
        </Button>
        <Button variant="primary" icon={Save} size="bar"
          onClick={project.saveFromCheck}
        >
          Save
        </Button>
      </div>
    </div>
  );
}
