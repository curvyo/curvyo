// The Share tab's parts on a cloud's origin (`specs/yccg-cloud/ux-notes.md` 5.1 to 5.3): the
// read-only Server row with Copy, and the one line where nothing of the cloud can work here.

import { Check, Copy, QrCode } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { PRESSED } from "@/components/ui/looks";
import { IconButton } from "@/components/ui/icon-button";
import { AlertLine } from "@/components/ui/notice";
import { TextLink } from "@/components/ui/text-link";
import { Tooltip } from "@/components/ui/tooltip";
import { qrSide } from "@/lib/cloudOrigin";
import { type CloudLine, type CloudQr, cloudQr, cloudTexts } from "@/lib/cloudLine";
import { copyFeedback } from "@/lib/copyFeedback";
import { viewShown } from "@/lib/relaySocket";

/** The alert line, with its text link when it has one. */
export function CloudLineView({ line }: { line: CloudLine }) {
  return (
    <div className="flex flex-col gap-1">
      <AlertLine>{line.text}</AlertLine>
      {line.href !== "" ? (
        <TextLink href={line.href} external={line.newTab} className="self-start text-xs">
          {line.link}
        </TextLink>
      ) : null}
    </div>
  );
}

/** The row as drawn: `copied` for the 2 s after a copy (the `Check` glyph and the hidden status
 * "Copied"; the name and the tooltip stay "Copy address"). */
export function CloudAddressRowView({
  address,
  copied,
  onCopy,
  qr = null,
  qrOpen = false,
  onQrToggle,
}: {
  address: string;
  copied: boolean;
  onCopy: () => void;
  /** The cloud's address as a code; `null` where there is none (ux-notes 6.2). */
  qr?: CloudQr | null;
  qrOpen?: boolean;
  onQrToggle?: () => void;
}) {
  const shown = viewShown(address);
  const t = cloudTexts();
  return (
    <div className="flex flex-col gap-1">
      <span className="text-xs text-[var(--toolbar-icon)]">Server</span>
      <div className="flex items-center gap-2">
        <p className="min-w-0 flex-1 truncate text-sm text-[var(--toolbar-icon)] select-text" title={address}>
          {shown}
        </p>
        <Tooltip side="top" content={t.copyAddress}>
          <IconButton aria-label={t.copyAddress} icon={copied ? Check : Copy} onClick={onCopy} />
        </Tooltip>
        {qr !== null ? (
          <Tooltip side="top" content={t.showQr}>
            <IconButton
              aria-label={t.showQr}
              aria-pressed={qrOpen}
              className={`${PRESSED} aria-pressed:hover:bg-[var(--toolbar-icon-active-bg)]`}
              icon={QrCode}
              onClick={onQrToggle}
              onKeyDown={(event) => {
                // Escape on the toggle closes the code.
                if (event.key === "Escape" && qrOpen) {
                  event.stopPropagation();
                  onQrToggle?.();
                }
              }}
            />
          </Tooltip>
        ) : null}
        <span role="status" className="sr-only">
          {copied ? t.copied : ""}
        </span>
      </div>
      {qr !== null && qrOpen ? <AddressQrView qr={qr} /> : null}
    </div>
  );
}

/** The code as a square of whole pixels per module, at most 160 px: black modules on white with the quiet zone inside, in both themes
 * (scanners need the contrast, so no theme token). Drawn from path data, no image file. */
export function AddressQrView({ qr }: { qr: CloudQr }) {
  const side = qrSide(qr.size);
  return (
    <svg
      role="img"
      aria-label={qr.label}
      viewBox={`0 0 ${qr.size} ${qr.size}`}
      width={side}
      height={side}
      shapeRendering="crispEdges"
      className="self-start"
    >
      <rect width={qr.size} height={qr.size} fill="#ffffff" />
      <path d={qr.path} fill="#000000" />
    </svg>
  );
}

/** The Server row on the cloud's origin: the address, read-only, with Copy (ux-notes 5.1). */
export function CloudAddressRow({ address }: { address: string }) {
  const [copied, setCopied] = useState(false);
  const feedback = useRef<ReturnType<typeof copyFeedback> | null>(null);
  useEffect(() => {
    const made = copyFeedback(setCopied, {
      setTimeout: (run, ms) => window.setTimeout(run, ms),
      clearTimeout: (id) => window.clearTimeout(id),
    });
    feedback.current = made;
    return () => made.dispose();
  }, []);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(viewShown(address));
      feedback.current?.copied();
    } catch {
      // The clipboard refused: the address stays selectable as text.
    }
  };
  const [qrOpen, setQrOpen] = useState(false);
  // A render body: the module may not be loaded yet.
  const qr = cloudQr(address);
  return (
    <CloudAddressRowView
      address={address}
      copied={copied}
      onCopy={() => void copy()}
      qr={qr}
      qrOpen={qrOpen}
      onQrToggle={() => setQrOpen((open) => !open)}
    />
  );
}
