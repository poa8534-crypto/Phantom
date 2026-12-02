import { Component, type ErrorInfo, type ReactNode } from 'react';

interface Props {
  children: ReactNode;
  /** Shown instead of a full-screen message. Use for optional decoration (the orb). */
  quiet?: boolean;
  /** Fill the surrounding panel instead of the window. */
  inline?: boolean;
  label?: string;
}

/**
 * A render error must never leave a blank window. Challenge data lives in the
 * backend, so reloading the interface loses nothing.
 */
export class ErrorBoundary extends Component<Props, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: Error) {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    console.error(`[${this.props.label ?? 'ui'}]`, error, info.componentStack);
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    if (this.props.quiet) return null;
    return (
      <div className={`${this.props.inline ? 'flex-1 min-h-0' : 'h-screen w-screen'} bg-[#030504] text-emerald-300 font-mono text-xs flex items-center justify-center p-6`}>
        <div className="max-w-md space-y-3 text-center">
          <div className="text-sm font-semibold text-emerald-100">The interface hit a problem</div>
          <p className="text-emerald-400/80">
            Your challenges, notes and runs are saved by the app and are not lost.
          </p>
          <pre className="text-left whitespace-pre-wrap break-words max-h-32 overflow-auto rounded-lg border border-emerald-500/25 p-2 text-[11px] text-emerald-200/80">
            {String(error.message || error).slice(0, 600)}
          </pre>
          <div className="flex justify-center gap-3">
            <button type="button" className="underline" onClick={() => this.setState({ error: null })}>
              Try again
            </button>
            <button type="button" className="underline" onClick={() => location.reload()}>
              Reload the interface
            </button>
          </div>
        </div>
      </div>
    );
  }
}
