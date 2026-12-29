/**
 * The terminal that the user's own Claude Code runs in. There is one per
 * window; it lives on while the panel shows something else.
 */
import { FitAddon } from '@xterm/addon-fit';
import { Terminal } from '@xterm/xterm';
import '@xterm/xterm/css/xterm.css';
import { create } from 'zustand';
import { backend } from '../../services/backend';
import { applyFromClaude, lookingAt } from '../../stores/agent';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';
import type { AgentEvent } from '../../types/model';

interface TerminalState {
  phase: 'idle' | 'running' | 'ended';
  error: string | null;
}
export const useTerminal = create<TerminalState>(() => ({ phase: 'idle', error: null }));

const notify = (e: unknown) => useProject.getState().notify((e as Error).message);

let shown: { term: Terminal; fit: FitAddon; host: HTMLDivElement } | null = null;
/** Counts starts: what an ended session still sends is dropped. */
let session = 0;

function terminal() {
  if (shown) return shown;
  const term = new Terminal({
    fontFamily: 'Menlo, Consolas, "DejaVu Sans Mono", monospace',
    fontSize: 12,
    cursorBlink: true,
    macOptionClickForcesSelection: true,
    theme: { background: '#1b1a18', foreground: '#e9e6e0' },
    linkHandler: { activate: (_e, url) => void backend.openExternal(url).catch(notify) },
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  const host = document.createElement('div');
  const type = (text: string) => {
    if (useTerminal.getState().phase === 'running') void backend.claudeCodeInput(text).catch(notify);
  };
  term.onData(type);
  term.onResize(({ cols, rows }) => {
    if (useTerminal.getState().phase === 'running') void backend.claudeCodeResize(cols, rows).catch(notify);
  });
  // Shift+Enter begins a new line; a terminal would send it like Enter.
  term.attachCustomKeyEventHandler((e) => {
    if (e.key !== 'Enter' || !e.shiftKey || e.isComposing) return true;
    if (e.type === 'keydown') type('\x1b\r');
    e.preventDefault();
    return false;
  });
  return (shown = { term, fit, host });
}

async function answerPicture(e: Extract<AgentEvent, { type: 'picture' }>) {
  let answer: Uint8Array | string;
  try {
    const { agentPicture } = await import('./pictures');
    answer = await agentPicture(e.request);
  } catch (err) {
    answer = (err as Error).message || 'unknown error';
  }
  await backend.agentPicture(e.id, answer).catch(notify);
}

/** Tell the backend what the user looks at, for their next message. */
let told = '';
function tell() {
  const { level, selected } = lookingAt();
  const now = JSON.stringify([level, selected]);
  if (now === told) return;
  told = now;
  void backend.claudeCodeContext(level, selected).catch(notify);
}
let watching: (() => void)[] = [];

/** Start Claude Code, or start it again. */
export async function start() {
  const { term } = terminal();
  const mine = ++session;
  term.reset();
  useTerminal.setState({ phase: 'running', error: null });
  told = '';
  tell();
  if (!watching.length) watching = [useEditor.subscribe(tell), useProject.subscribe(tell)];
  try {
    await backend.claudeCodeStart(term.cols, term.rows, {
      output: (d) => { if (mine === session) term.write(d); },
      ended: () => { if (mine === session) over(null); },
      event: (e) => { if (e.type === 'picture') void answerPicture(e); },
      update: applyFromClaude,
    });
  } catch (e) {
    if (mine === session) over((e as Error).message);
  }
}

function over(error: string | null) {
  watching.forEach((f) => f());
  watching = [];
  useTerminal.setState({ phase: 'ended', error });
}

/** End the session when the user disconnects. */
export function close() {
  session++;
  over(null);
  useTerminal.setState({ phase: 'idle' });
  shown?.term.dispose();
  shown?.host.remove();
  shown = null;
}

/** Show the terminal in `parent`; returns what takes it out again. */
export function show(parent: HTMLElement): () => void {
  const { term, fit, host } = terminal();
  parent.append(host);
  if (!term.element) term.open(host);
  const refit = () => { if (host.clientWidth && host.clientHeight) fit.fit(); };
  refit();
  const watch = new ResizeObserver(refit);
  watch.observe(parent);
  if (useTerminal.getState().phase === 'idle') void start();
  term.focus();
  return () => {
    watch.disconnect();
    host.remove();
  };
}
