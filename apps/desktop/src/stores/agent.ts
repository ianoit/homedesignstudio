/**
 * The chat with the Claude agent. The conversation itself lives in Rust
 * (crates/hds-agent); this is what the panel shows of it.
 */
import { create } from 'zustand';
import { backend } from '../services/backend';
import { allSelected } from '../lib/multiselect';
import { nextFrames } from '../lib/capture';
import type { AgentEvent, AgentStatus, Update } from '../types/model';
import { useEditor } from './editor';
import { useProject } from './project';

export type ChatItem =
  | { type: 'user'; text: string }
  | { type: 'text'; text: string; note: boolean }
  | { type: 'tool'; id: string; name: string; count: number; state: 'running' | 'ok' | 'failed'; title: string; picture: string | null }
  | { type: 'info'; text: string }
  | { type: 'error'; text: string };

interface AgentState {
  status: AgentStatus | null;
  items: ChatItem[];
  busy: boolean;
  /** Waiting for Claude's next words. */
  thinking: boolean;
  stopping: boolean;
  draft: string;
  /** Tokens of this chat. */
  usage: { input: number; cached: number; output: number };
  loadStatus: () => Promise<void>;
  /** Connect with an API key, or with this computer's sign-in (`null`). Throws with a message for the user. */
  connect: (key: string | null) => Promise<void>;
  /** Use the Claude Code installed on this computer. Throws with a message for the user. */
  useClaudeCode: () => Promise<void>;
  disconnect: () => Promise<void>;
  setModel: (id: string) => Promise<void>;
  setDraft: (draft: string) => void;
  send: (text: string) => Promise<void>;
  stop: () => Promise<void>;
  /** New chat about the same project. */
  reset: () => Promise<void>;
  /** Another project was opened: the backend has ended the chat. */
  clear: () => void;
}

const EMPTY = { items: [] as ChatItem[], busy: false, thinking: false, stopping: false, usage: { input: 0, cached: 0, output: 0 } };

/** Chat the arriving events belong to; those of an ended chat are dropped. */
let chat = 0;

/** The chat after one event (pure). */
export function withEvent(items: ChatItem[], e: AgentEvent): ChatItem[] {
  const last = items[items.length - 1];
  const tool = (id: string, change: Partial<Extract<ChatItem, { type: 'tool' }>>) => items.map((i) => (i.type === 'tool' && i.id === id ? { ...i, ...change } : i));
  switch (e.type) {
    case 'textStart':
      return [...items, { type: 'text', text: '', note: e.note }];
    case 'text':
      return last?.type === 'text' ? [...items.slice(0, -1), { ...last, text: last.text + e.delta }] : [...items, { type: 'text', text: e.delta, note: false }];
    case 'toolStart':
      return [...items, { type: 'tool', id: e.id, name: e.name, count: 0, state: 'running', title: '', picture: null }];
    case 'toolProgress':
      return tool(e.id, { count: e.count });
    case 'toolEnd':
      return tool(e.id, { state: e.ok ? 'ok' : 'failed', title: e.title });
    case 'restart': {
      // The unfinished reply comes again from its start.
      let n = items.length;
      for (; n > 0; n--) {
        const i = items[n - 1];
        if (!(i.type === 'text' || (i.type === 'tool' && i.state === 'running'))) break;
      }
      return items.slice(0, n);
    }
    default:
      return items;
  }
}

function forgetPictures(items: ChatItem[]) {
  for (const i of items) if (i.type === 'tool' && i.picture) URL.revokeObjectURL(i.picture);
}

/** Show a house that Claude started from nothing. */
async function showAll() {
  await nextFrames(2);
  window.dispatchEvent(new Event('hds:fit-plan'));
  if (!useEditor.getState().walk) useEditor.getState().requestCamera('perspective');
}

/** What "this" and "here" mean to Claude: the floor and the selection. */
export function lookingAt(): { level: string | null; selected: string[] } {
  const ed = useEditor.getState();
  const snap = useProject.getState().snapshot;
  const selected: string[] = allSelected(ed).map((s) => s.id);
  const sel = ed.selection;
  if (sel?.type === 'room') {
    const tag = snap?.rooms.find((r) => r.key === sel.key)?.tag;
    if (tag) selected.push(tag);
  }
  return { level: ed.levelId ?? snap?.document.levels[0]?.id ?? null, selected };
}

const isEmpty = () => !Object.keys(useProject.getState().snapshot?.document.walls ?? {}).length;

/** Take over a change that Claude made, and bring a house started from nothing into view. */
export function applyFromClaude(u: Update): boolean {
  const first = isEmpty() && Object.keys(u.snapshot.document.walls).length > 0;
  useProject.getState().applyUpdate(u);
  if (first) void showAll();
  return first;
}

export const useAgent = create<AgentState>((set, get) => {
  const notify = (e: unknown) => useProject.getState().notify((e as Error).message);

  async function drawPicture(e: Extract<AgentEvent, { type: 'picture' }>, mine: number) {
    let answer: Uint8Array | string;
    try {
      const { agentPicture } = await import('../features/agent/pictures');
      answer = await agentPicture(e.request);
      if (mine === chat) {
        const picture = URL.createObjectURL(new Blob([answer as BlobPart], { type: 'image/jpeg' }));
        // It belongs to the call being worked on: the first unfinished one.
        const at = get().items.findIndex((i) => i.type === 'tool' && i.state === 'running');
        if (at < 0) URL.revokeObjectURL(picture);
        else set((s) => ({ items: s.items.map((i, n) => (n === at ? { ...i, picture } as ChatItem : i)) }));
      }
    } catch (err) {
      answer = (err as Error).message || 'unknown error';
    }
    await backend.agentPicture(e.id, answer).catch(notify);
  }

  return {
    status: null,
    draft: '',
    ...EMPTY,
    loadStatus: async () => {
      try {
        set({ status: await backend.agentStatus() });
      } catch (e) {
        notify(e);
      }
    },
    connect: async (key) => {
      const status = await backend.agentConnect(key);
      get().clear();
      set({ status });
    },
    useClaudeCode: async () => {
      const status = await backend.agentUseClaudeCode();
      get().clear();
      set({ status });
    },
    disconnect: async () => {
      try {
        get().clear();
        set({ status: await backend.agentDisconnect() });
      } catch (e) {
        notify(e);
        await get().loadStatus();
      }
    },
    setModel: async (id) => {
      try {
        set({ status: await backend.agentSetModel(id) });
      } catch (e) {
        notify(e);
      }
    },
    setDraft: (draft) => set({ draft }),
    send: async (raw) => {
      const text = raw.trim();
      if (!text || get().busy) return;
      const mine = chat;
      const { level, selected } = lookingAt();
      let shown = false;
      set((s) => ({ items: [...s.items, { type: 'user', text }], busy: true, thinking: true, stopping: false, draft: '' }));
      const onEvent = (e: AgentEvent) => {
        if (mine !== chat) return;
        if (e.type === 'picture') void drawPicture(e, mine);
        else if (e.type === 'usage') set((s) => ({ usage: { input: s.usage.input + e.input, cached: s.usage.cached + e.cached, output: s.usage.output + e.output } }));
        else set((s) => ({ items: withEvent(s.items, e), thinking: s.busy && (e.type === 'thinking' || e.type === 'toolEnd' || e.type === 'restart') }));
      };
      try {
        const out = await backend.agentSend(text, level, selected, onEvent, (u) => {
          if (mine !== chat) return;
          shown = applyFromClaude(u) || shown;
        });
        if (mine !== chat) return;
        // The house has grown since: floors, roof, garden.
        if (shown) void showAll();
        set((s) => {
          // What was still being written when it ended was not carried out.
          let items = s.items.filter((i) => !(i.type === 'tool' && i.state === 'running'));
          let draft = s.draft;
          if (out.error) {
            if (out.unsent) {
              // Back into the input, to be sent again.
              items = items.slice(0, items.map((i) => i.type).lastIndexOf('user'));
              draft = draft || text;
            }
            items = [...items, { type: 'error', text: out.error }];
          } else if (out.end === 'stopped') items = [...items, { type: 'info', text: 'Stopped. Changes made so far are kept; undo takes them back.' }];
          else if (out.end === 'paused') items = [...items, { type: 'info', text: 'Claude has worked on this for a long time. Write "continue" to let it go on.' }];
          return { items, draft };
        });
      } catch (e) {
        if (mine === chat) set((s) => ({ items: [...s.items, { type: 'error', text: (e as Error).message }] }));
      } finally {
        if (mine === chat) set({ busy: false, thinking: false, stopping: false });
      }
    },
    stop: async () => {
      set({ stopping: true });
      await backend.agentStop().catch(notify);
    },
    reset: async () => {
      get().clear();
      await backend.agentReset().catch(notify);
    },
    clear: () => {
      chat++;
      forgetPictures(get().items);
      set(EMPTY);
    },
  };
});
