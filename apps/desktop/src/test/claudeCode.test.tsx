// @vitest-environment jsdom
/** The user's own Claude Code in the panel: the terminal is replaced, everything around it is real. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { AgentEvent, AgentStatus, Update } from '../types/model';
import { FIXTURE, installDom } from './dom';

const off: AgentStatus = { source: null, environment: false, claudeCode: true, model: 'm', models: [{ id: 'm', label: 'M', note: '' }] };
const on: AgentStatus = { ...off, source: 'claudeCode' };
type On = { output: (d: Uint8Array) => void; ended: (code: number) => void; event: (e: AgentEvent) => void; update: (u: Update) => void };
let run: On;
const b = {
  agentStatus: vi.fn(async () => off),
  agentUseClaudeCode: vi.fn(async () => on),
  agentDisconnect: vi.fn(async () => off),
  agentPicture: vi.fn(async (_id: number, _p: Uint8Array | string) => {}),
  claudeCodeStart: vi.fn(async (_c: number, _r: number, o: On) => { run = o; }),
  claudeCodeInput: vi.fn(async (_t: string) => {}),
  claudeCodeResize: vi.fn(async (_c: number, _r: number) => {}),
  claudeCodeContext: vi.fn(async (_l: string | null, _s: string[]) => {}),
  openExternal: vi.fn(async (_u: string) => {}),
};
vi.mock('../services/backend', () => ({ isTauri: () => false, backend: b }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn(), ask: vi.fn(async () => true) }));
vi.mock('../features/agent/pictures', () => ({ agentPicture: async () => new Uint8Array([1]) }));
vi.mock('@xterm/xterm/css/xterm.css', () => ({}));
vi.mock('@xterm/addon-fit', () => ({ FitAddon: class { fit() {} } }));

class FakeTerminal {
  static last: FakeTerminal;
  cols = 80;
  rows = 24;
  text = '';
  element: HTMLElement | undefined;
  type: (t: string) => void = () => {};
  key: (e: KeyboardEvent) => boolean = () => true;
  constructor() { FakeTerminal.last = this; }
  loadAddon() {}
  onData(f: (t: string) => void) { this.type = f; }
  onResize() {}
  attachCustomKeyEventHandler(f: (e: KeyboardEvent) => boolean) { this.key = f; }
  open(host: HTMLElement) { this.element = host; }
  reset() { this.text = ''; }
  focus() {}
  dispose() {}
  write(d: Uint8Array) { this.text += new TextDecoder().decode(d); }
}
vi.mock('@xterm/xterm', () => ({ Terminal: FakeTerminal }));

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { useAgent } = await import('../stores/agent');
const { AgentPanel } = await import('../features/agent/AgentPanel');
const terminal = await import('../features/agent/terminal');

installDom();
globalThis.ResizeObserver ??= class { observe() {} unobserve() {} disconnect() {} };

beforeEach(() => {
  terminal.close();
  vi.clearAllMocks();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1, toasts: [] });
  useEditor.setState(useEditor.getInitialState());
  useAgent.setState({ status: off });
});
afterEach(cleanup);

async function open() {
  render(<AgentPanel />);
  await act(async () => { fireEvent.click(screen.getByText('Open Claude Code')); });
  await screen.findByTestId('claude-code');
}
const bytes = (s: string) => new TextEncoder().encode(s);

describe('Claude Code in the panel', () => {
  it('is offered with the way to install it when it is missing', async () => {
    useAgent.setState({ status: { ...off, claudeCode: false } });
    render(<AgentPanel />);
    fireEvent.click(screen.getByText('How to install Claude Code'));
    expect(b.openExternal).toHaveBeenCalledWith('https://code.claude.com/docs/en/setup');
    await act(async () => { fireEvent.click(screen.getByText('Look again')); });
    expect(screen.getByText('Open Claude Code')).toBeTruthy();
    expect(b.claudeCodeStart).not.toHaveBeenCalled();
  });

  it('shows what it prints, sends what is typed and takes over its changes', async () => {
    await open();
    expect(b.claudeCodeStart).toHaveBeenCalledTimes(1);
    run.output(bytes('Hello'));
    expect(FakeTerminal.last.text).toBe('Hello');
    FakeTerminal.last.type('hai');
    expect(b.claudeCodeInput).toHaveBeenLastCalledWith('hai');
    const enter = new KeyboardEvent('keydown', { key: 'Enter', shiftKey: true });
    expect(FakeTerminal.last.key(enter)).toBe(false);
    expect(b.claudeCodeInput).toHaveBeenLastCalledWith('\x1b\r');
    const revision = FIXTURE.revision + 1;
    act(() => run.update({ snapshot: { ...structuredClone(FIXTURE), revision }, scene: { full: false, upserts: [], removed: [] } }));
    expect(useProject.getState().snapshot!.revision).toBe(revision);
    run.event({ type: 'picture', id: 5, request: { view: 'plan', level: FIXTURE.document.levels[0].id, from: null, to: null } });
    await vi.waitFor(() => expect(b.agentPicture).toHaveBeenCalledWith(5, new Uint8Array([1])));
  });

  it('tells it what the user looks at', async () => {
    await open();
    const level = FIXTURE.document.levels[0].id;
    expect(b.claudeCodeContext).toHaveBeenLastCalledWith(level, []);
    const wall = Object.keys(FIXTURE.document.walls)[0];
    act(() => useEditor.getState().select({ type: 'wall', id: wall }));
    expect(b.claudeCodeContext).toHaveBeenLastCalledWith(level, [wall]);
  });

  it('goes on while another panel is shown, and can be started again', async () => {
    await open();
    cleanup();
    run.output(bytes('still here'));
    render(<AgentPanel />);
    await screen.findByTestId('claude-code');
    expect(b.claudeCodeStart).toHaveBeenCalledTimes(1);
    expect(FakeTerminal.last.text).toBe('still here');
    const old = run;
    act(() => run.ended(0));
    expect(screen.getByRole('status').textContent).toContain('has ended');
    b.claudeCodeInput.mockClear();
    FakeTerminal.last.type('x');
    expect(b.claudeCodeInput).not.toHaveBeenCalled();
    await act(async () => { fireEvent.click(screen.getByText('Start again')); });
    expect(b.claudeCodeStart).toHaveBeenCalledTimes(2);
    old.output(bytes('late'));
    act(() => old.ended(0));
    expect(FakeTerminal.last.text).toBe('');
    expect(screen.queryByRole('status')).toBeNull();
  });

  it('says why it could not start, and closes', async () => {
    b.claudeCodeStart.mockRejectedValueOnce(new Error('Claude Code could not be started: no'));
    await open();
    expect(screen.getByRole('alert').textContent).toContain('could not be started');
    await act(async () => { fireEvent.click(screen.getByText('Close')); });
    expect(b.agentDisconnect).toHaveBeenCalled();
    expect(screen.getByTestId('agent-setup')).toBeTruthy();
  });
});
