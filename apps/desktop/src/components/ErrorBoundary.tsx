/**
 * Keeps one part of the window (plan, 3D view, panels, dialogs) from taking
 * the whole app down: a render error shows a short message with "Try again"
 * and is written to the log file. The project itself lives in Rust and is
 * not affected.
 */
import { Component, type ErrorInfo, type ReactNode } from 'react';
import { backend } from '../services/backend';

interface Props { area: string; children: ReactNode; compact?: boolean }
interface State { error: Error | null }

export function reportError(where: string, e: unknown) {
  const err = e instanceof Error ? e : new Error(String(e));
  void backend.logClientError(`${where}: ${err.message}\n${err.stack ?? ''}`).catch(() => undefined);
}

export class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    reportError(this.props.area, Object.assign(error, { stack: `${error.stack ?? ''}\n${info.componentStack ?? ''}` }));
  }

  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div className={`error-box ${this.props.compact ? 'error-box-compact' : ''}`} role="alert" data-testid={`error-${this.props.area}`}>
        <strong>The {this.props.area} stopped working.</strong>
        <span>Your project is safe. {error.message}</span>
        <button className="btn px-3" onClick={() => this.setState({ error: null })}>Try again</button>
      </div>
    );
  }
}
