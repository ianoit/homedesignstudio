// @vitest-environment jsdom
/** The chat with the Claude agent: sign-in, a message from start to end, errors, and what happens around it. */
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen } from '@testing-library/react';
import type { AgentEvent, AgentOutcome, AgentStatus, Update } from '../types/model';
import { FIXTURE, installDom } from './dom';

const MODELS = [{ id: 'claude-opus-5-6', label: 'Opus 5.6', note: 'Best designs' }, { id: 'claude-haiku-5-5', label: 'Haiku 5.5', note: 'Lowest cost' }];
const off: AgentStatus = { source: null, environment: false, claudeCode: false, model: MODELS[0].id, models: MODELS };
const on: AgentStatus = { ...off, source: 'key' };

/** The message being worked on, driven by the test. */
let job: { text: string; level: string | null; selected: string[]; event: (e: AgentEvent) => void; update: (u: Update) => void; end: (o: AgentOutcome) => void };
const b = {
  agentStatus: vi.fn(async () => on),
  agentConnect: vi.fn(async (_k: string | null) => on),
  agentUseClaudeCode: vi.fn(async () => ({ ...on, source: 'claudeCode' as const })),
  agentDisconnect: vi.fn(async () => off),
  agentSetModel: vi.fn(async (model: string) => ({ ...on, model })),
  agentSend: vi.fn((text: string, level: string | null, selected: string[], event: (e: AgentEvent) => void, update: (u: Update) => void) =>
    new Promise<AgentOutcome>((end) => { job = { text, level, selected, event, update, end }; })),
  agentStop: vi.fn(async () => {}),
  agentReset: vi.fn(async () => {}),
  agentPicture: vi.fn(async (_id: number, _p: Uint8Array | string) => {}),
  openExternal: vi.fn(async (_u: string) => {}),
  refresh: vi.fn(),
  newProject: vi.fn(),
};
vi.mock('../services/backend', () => ({ isTauri: () => false, backend: b }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn(), ask: vi.fn(async () => true) }));
const picture = vi.fn();
vi.mock('../features/agent/pictures', () => ({ agentPicture: (r: unknown) => picture(r) }));

const { useProject } = await import('../stores/project');
const { useEditor } = await import('../stores/editor');
const { useAgent, withEvent } = await import('../stores/agent');
const { AgentPanel } = await import('../features/agent/AgentPanel');
const { Markdown } = await import('../features/agent/Markdown');
const { newProject } = await import('../features/project/actions');

installDom();
URL.createObjectURL = () => 'blob:picture';
URL.revokeObjectURL = () => {};

beforeEach(() => {
  vi.clearAllMocks();
  useProject.setState({ snapshot: structuredClone(FIXTURE), scene: new Map(), sceneVersion: 1, toasts: [] });
  useEditor.setState(useEditor.getInitialState());
  useAgent.getState().clear();
  useAgent.setState({ status: on, draft: '' });
});
afterEach(cleanup);

const input = () => screen.getByTestId('agent-input') as HTMLTextAreaElement;
async function say(text: string) {
  fireEvent.change(input(), { target: { value: text } });
  await act(async () => { fireEvent.keyDown(input(), { key: 'Enter' }); });
}
const events = (...list: AgentEvent[]) => act(async () => list.forEach((e) => job.event(e)));
const end = (o: Partial<AgentOutcome>) => act(async () => job.end({ end: null, error: null, unsent: false, ...o }));
const update = (revision: number, full = false): Update => ({ snapshot: { ...structuredClone(FIXTURE), revision }, scene: { full, upserts: [], removed: [] } });

describe('connecting', () => {
  it('asks for a key, shows why it was refused, then opens the chat', async () => {
    useAgent.setState({ status: null });
    b.agentStatus.mockResolvedValueOnce(off);
    render(<AgentPanel />);
    const field = await screen.findByLabelText('API key');
    expect(screen.queryByText(/sign-in on this computer/)).toBeNull();
    b.agentConnect.mockRejectedValueOnce(new Error('Anthropic did not accept the sign-in.'));
    fireEvent.change(field, { target: { value: 'sk-ant-bad' } });
    await act(async () => { fireEvent.click(screen.getByText('Connect')); });
    expect(screen.getByRole('alert').textContent).toContain('did not accept');
    fireEvent.change(field, { target: { value: 'sk-ant-good' } });
    await act(async () => { fireEvent.click(screen.getByText('Connect')); });
    expect(b.agentConnect).toHaveBeenLastCalledWith('sk-ant-good');
    expect(screen.getByTestId('agent-chat')).toBeTruthy();
  });

  it('uses the sign-in of the computer only when asked to', async () => {
    useAgent.setState({ status: { ...off, environment: true } });
    render(<AgentPanel />);
    expect(b.agentConnect).not.toHaveBeenCalled();
    await act(async () => { fireEvent.click(screen.getByText(/sign-in on this computer/)); });
    expect(b.agentConnect).toHaveBeenCalledWith(null);
    await act(async () => { fireEvent.click(screen.getByText('Disconnect')); });
    expect(screen.getByTestId('agent-setup')).toBeTruthy();
  });
});

describe('a message', () => {
  it('shows text, work and pictures as they arrive and applies the changes', async () => {
    const sofa = Object.values(FIXTURE.document.furniture)[0];
    useEditor.getState().select({ type: 'furniture', id: sofa.id });
    render(<AgentPanel />);
    await say('Turn this');
    expect(job).toMatchObject({ text: 'Turn this', level: FIXTURE.document.levels[0].id, selected: [sofa.id] });
    expect(input().value).toBe('');
    expect(screen.getByText('Thinking…')).toBeTruthy();
    // Enter does not send while Claude works; the text stays.
    await say('And then');
    expect(b.agentSend).toHaveBeenCalledTimes(1);
    expect(input().value).toBe('And then');

    await events({ type: 'textStart', note: false }, { type: 'text', delta: 'I will ' }, { type: 'text', delta: '**turn** it.' },
      { type: 'toolStart', id: 'a', name: 'apply_design' }, { type: 'toolProgress', id: 'a', count: 2 });
    expect(screen.getByText('turn').tagName).toBe('STRONG');
    expect(screen.getByText('Preparing changes (2)…')).toBeTruthy();
    await act(async () => job.update(update(FIXTURE.revision + 1)));
    expect(useProject.getState().snapshot!.revision).toBe(FIXTURE.revision + 1);
    await events({ type: 'toolEnd', id: 'a', ok: true, title: 'Sofa turned' }, { type: 'toolStart', id: 'v', name: 'view_design' });
    expect(screen.getByText('Sofa turned')).toBeTruthy();

    picture.mockResolvedValueOnce(new Uint8Array([1]));
    const request = { view: 'plan', level: job.level!, from: null, to: null } as const;
    await events({ type: 'picture', id: 7, request });
    await vi.waitFor(() => expect(b.agentPicture).toHaveBeenCalledWith(7, new Uint8Array([1])));
    expect(screen.getByAltText('What Claude saw')).toBeTruthy();
    picture.mockRejectedValueOnce(new Error('there is nothing to see yet'));
    await events({ type: 'picture', id: 8, request });
    await vi.waitFor(() => expect(b.agentPicture).toHaveBeenCalledWith(8, 'there is nothing to see yet'));

    await events({ type: 'toolEnd', id: 'v', ok: true, title: 'Looked at the floor plan' }, { type: 'usage', input: 2000, cached: 1000, output: 300 });
    await end({ end: 'done' });
    expect(screen.queryByText('Thinking…')).toBeNull();
    expect(screen.getByText(/2.0k tokens read \(50% from cache\), 300 written/)).toBeTruthy();
    expect(screen.getByLabelText('Send')).toBeTruthy();
  });

  it('that was never answered goes back into the input', async () => {
    render(<AgentPanel />);
    await say('A house');
    await end({ error: 'Claude could not be reached.', unsent: true });
    expect(input().value).toBe('A house');
    expect(screen.getAllByRole('alert')).toHaveLength(1);
    expect(useAgent.getState().items.map((i) => i.type)).toEqual(['error']);
  });

  it('can be stopped; work that was only being written disappears', async () => {
    render(<AgentPanel />);
    await say('A house');
    await events({ type: 'toolStart', id: 'a', name: 'apply_design' });
    await act(async () => { fireEvent.click(screen.getByLabelText('Stop')); });
    expect(b.agentStop).toHaveBeenCalled();
    await end({ end: 'stopped' });
    expect(useAgent.getState().items.map((i) => i.type)).toEqual(['user', 'info']);
  });

  it('starts the reply over after a broken connection, keeping finished work', () => {
    let items = withEvent([{ type: 'user', text: 'x' }], { type: 'toolStart', id: 'a', name: 'apply_design' });
    items = withEvent(items, { type: 'toolEnd', id: 'a', ok: true, title: 'Walls' });
    const kept = items;
    items = withEvent(withEvent(items, { type: 'text', delta: 'Now the' }), { type: 'toolStart', id: 'b', name: 'apply_design' });
    expect(withEvent(items, { type: 'restart' })).toEqual(kept);
  });

  it('for a closed project no longer reaches the new one', async () => {
    render(<AgentPanel />);
    await say('A house');
    const old = job;
    b.newProject.mockResolvedValueOnce(update(0, true));
    await act(async () => { await newProject(); });
    expect(useAgent.getState()).toMatchObject({ items: [], busy: false });
    await act(async () => { old.event({ type: 'text', delta: 'late' }); old.update(update(99)); old.end({ end: 'stopped', error: null, unsent: false }); });
    expect(useAgent.getState().items).toEqual([]);
    expect(useProject.getState().snapshot!.revision).toBe(0);
  });
});

describe('updates out of order', () => {
  it('fetch the whole state instead of applying an old change', async () => {
    const { applyUpdate } = useProject.getState();
    applyUpdate(update(FIXTURE.revision + 2));
    b.refresh.mockResolvedValueOnce(update(FIXTURE.revision + 3, true));
    applyUpdate(update(FIXTURE.revision + 1));
    expect(useProject.getState().snapshot!.revision).toBe(FIXTURE.revision + 2);
    await vi.waitFor(() => expect(useProject.getState().snapshot!.revision).toBe(FIXTURE.revision + 3));
  });
});

describe('formatting', () => {
  it('shows lists and emphasis, and never HTML from the reply', () => {
    const { container } = render(<Markdown text={'## Rooms\nThe house has:\n- *two* bedrooms\n- a `bath`\n\n1. walls\n2. <img src=x onerror=alert(1)>'} />);
    expect(container.querySelectorAll('ul li')).toHaveLength(2);
    expect(container.querySelectorAll('ol li')).toHaveLength(2);
    expect(container.querySelector('em')!.textContent).toBe('two');
    expect(container.querySelector('img')).toBeNull();
    expect(container.textContent).toContain('<img src=x');
  });
});
