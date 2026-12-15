import { RotateCcw } from "lucide-react";
import { Component, type ErrorInfo, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { AlertLine } from "@/components/ui/notice";

/** The message a thrown value carries, as a line of text. */
export function errorMessage(error: unknown): string {
  return error instanceof Error && error.message !== "" ? error.message : String(error);
}

interface Props {
  /** What is drawn in place of the children once one of them throws while rendering. */
  fallback: (error: unknown, reset: () => void) => ReactNode;
  /** Names the place in the console line ("Machine pane"). */
  where: string;
  children: ReactNode;
}

/**
 * A render error in `children` is caught here and `fallback` is drawn in their place, so the rest
 * of the app stays usable (`docs/design-system.md`, "Failures"). It resets on "Try again"; a
 * caller starts it fresh for another subject by giving it a new `key`. Event handlers and async
 * code are not caught: that is React's rule for boundaries.
 */
export class ErrorBoundary extends Component<Props, { error: unknown; failed: boolean }> {
  state = { error: null as unknown, failed: false };

  static getDerivedStateFromError(error: unknown) {
    return { error, failed: true };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error(`${this.props.where} stopped working`, error, info.componentStack);
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return this.props.fallback(this.state.error, () => this.setState({ error: null, failed: false }));
  }
}

/** A side pane's fallback: the failure line, the message in small text, one "Try again". */
export function PaneFailure({ error, onRetry }: { error: unknown; onRetry: () => void }) {
  return (
    <div className="flex flex-col items-start gap-2 p-3">
      <AlertLine>This panel stopped working.</AlertLine>
      <p className="text-xs break-words text-[var(--panel-muted-fg)]">{errorMessage(error)}</p>
      <Button icon={RotateCcw} onClick={onRetry}>
        Try again
      </Button>
    </div>
  );
}

/** The last net's fallback: plain inline styles, nothing that depends on the app's state or CSS. */
export function RootFailure({ error }: { error: unknown }) {
  return (
    <div
      role="alert"
      style={{ padding: 24, fontFamily: "system-ui, sans-serif", color: "#222", background: "#fff", minHeight: "100vh" }}
    >
      <p style={{ fontSize: 18, fontWeight: 600, margin: "0 0 8px" }}>Curvyo stopped working.</p>
      <p style={{ fontSize: 13, color: "#555", margin: "0 0 16px", wordBreak: "break-word" }}>{errorMessage(error)}</p>
      <button type="button" style={{ font: "inherit", padding: "6px 12px" }} onClick={() => window.location.reload()}>
        Reload
      </button>
    </div>
  );
}
