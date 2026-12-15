// What the desktop's Account block adds under a pressed provider button
// (`specs/yccg-cloud/ux-notes.md` 16.3): the waiting row with Cancel, and when no browser could be
// opened the start address to copy. Every sentence is Rust's (`account_app_text`).

import { Check, Copy, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { MUTED } from "@/components/panel/devicesUi";
import { Button } from "@/components/ui/button";
import { IconButton } from "@/components/ui/icon-button";
import { AlertLine } from "@/components/ui/notice";
import { Tooltip } from "@/components/ui/tooltip";
import { accountAppTexts, accountTexts } from "@/lib/accountText";
import { cloudTexts } from "@/lib/cloudLine";
import { copyFeedback } from "@/lib/copyFeedback";
import { account_waiting_text } from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The start address, read-only, cut in the middle, with Copy address (ux-notes 5.1's button). */
function StartAddress({ address }: { address: string }) {
  const [copied, setCopied] = useState(false);
  const feedback = useRef<ReturnType<typeof copyFeedback> | null>(null);
  const copy = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    const made = copyFeedback(setCopied, {
      setTimeout: (run, ms) => window.setTimeout(run, ms),
      clearTimeout: (id) => window.clearTimeout(id),
    });
    feedback.current = made;
    copy.current?.focus();
    return () => made.dispose();
  }, []);
  const t = cloudTexts();
  const name = accountAppTexts().signInAddress;
  // Cut in the middle: the start of the address (the cloud) and its end (the state), never the
  // middle that nobody needs.
  const cut = address.length > 48 ? `${address.slice(0, 28)}...${address.slice(-14)}` : address;
  return (
    <div className="flex items-center gap-2">
      <p className="min-w-0 flex-1 select-text truncate font-mono text-xs text-[var(--toolbar-icon)]" title={address} aria-label={`${name}: ${address}`}>
        {cut}
      </p>
      {/* To the left: below it covers Cancel, above it the alert sentence. */}
      <Tooltip side="left" content={t.copyAddress}>
        <IconButton
          ref={copy}
          aria-label={t.copyAddress}
          icon={copied ? Check : Copy}
          onClick={() => {
            void navigator.clipboard.writeText(address).then(
              () => feedback.current?.copied(),
              () => undefined,
            );
          }}
        />
      </Tooltip>
      <span role="status" className="sr-only">
        {copied ? t.copied : ""}
      </span>
    </div>
  );
}

/** The row under the pressed button: the waiting line and Cancel, or the address to open by hand. */
export function WaitingRow({
  provider,
  address,
  onCancel,
}: {
  provider: string;
  address: string | null;
  onCancel: () => void;
}) {
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    // The one live control is Cancel; with the address shown, Copy address took the focus first.
    if (address === null) {
      cancel.current?.focus();
    }
  }, [address]);
  return (
    <div className="flex flex-col gap-1">
      {address === null ? null : (
        <>
          <AlertLine>{accountAppTexts().browserNotOpened}</AlertLine>
          <StartAddress address={address} />
        </>
      )}
      <div className="flex flex-wrap items-center gap-2">
        {address === null ? (
          <p role="status" aria-live="polite" className={MUTED}>
            {account_waiting_text(provider)}
          </p>
        ) : null}
        <Button ref={cancel} icon={X} className="ml-auto" onClick={onCancel}>
          {accountTexts().cancel}
        </Button>
      </div>
    </div>
  );
}
