/** Chat with the Claude design agent (right side of the window). */
import { lazy, Suspense, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { Icon } from '../../components/Icon';
import { backend } from '../../services/backend';
import { useAgent, type ChatItem } from '../../stores/agent';
import { useEditor } from '../../stores/editor';
import { useProject } from '../../stores/project';
import { allSelected } from '../../lib/multiselect';
import { CLAUDE_CODE_SETUP_URL, CLAUDE_KEYS_URL } from '../../types/model';
import { Markdown } from './Markdown';

// The terminal is only loaded by those who use it.
const ClaudeCodePanel = lazy(() => import('./ClaudeCodePanel'));

export function AgentPanel() {
  const { status, loadStatus } = useAgent();
  useEffect(() => {
    if (!status) void loadStatus();
  }, [status, loadStatus]);
  if (!status) return <div className="p-4 text-[var(--muted)]">Loading…</div>;
  if (status.source === 'claudeCode') return <Suspense fallback={<div className="p-4 text-[var(--muted)]">Loading…</div>}><ClaudeCodePanel /></Suspense>;
  return status.source ? <Chat /> : <Setup />;
}

const openLink = (url: string) => void backend.openExternal(url).catch((e: Error) => useProject.getState().notify(e.message));

function Setup() {
  const { status, connect, useClaudeCode, loadStatus } = useAgent();
  const [key, setKey] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const go = async (work: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await work();
    } catch (e) {
      setError((e as Error).message);
      setBusy(false);
    }
  };
  return (
    <form className="agent-setup" onSubmit={(e) => { e.preventDefault(); if (key.trim()) void go(() => connect(key)); }} data-testid="agent-setup">
      <h3>Design with Claude</h3>
      <p>Describe the house you want, or a change, in your own words. Claude draws it in this project, looks at the result and corrects it. You can undo everything it does.</p>
      {error && <div className="agent-error" role="alert">{error}</div>}
      <h4>With your Claude account</h4>
      <p>Runs the Claude Code installed on this computer inside this panel. You sign in there with your own account, for example a Pro or Max subscription. This app never sees your sign-in.</p>
      {status?.claudeCode
        ? <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void go(useClaudeCode)}>Open Claude Code</button>
        : (
          <>
            <p>Claude Code was not found on this computer.</p>
            <button type="button" className="btn btn-primary" onClick={() => openLink(CLAUDE_CODE_SETUP_URL)}>How to install Claude Code</button>
            <button type="button" className="btn" onClick={() => void loadStatus()}>Look again</button>
          </>
        )}
      <hr />
      <h4>With an API key</h4>
      <p>A chat made for this app. Anthropic bills the use to your API account; a subscription does not cover it.</p>
      <button type="button" className="link" onClick={() => openLink(CLAUDE_KEYS_URL)}>Get an API key in the Claude Console</button>
      <div className="field"><input type="password" autoComplete="off" spellCheck={false} aria-label="API key" placeholder="sk-ant-…" value={key} onChange={(e) => setKey(e.target.value)} disabled={busy} /></div>
      <button className="btn" disabled={busy || !key.trim()}>{busy && key.trim() ? 'Checking…' : 'Connect'}</button>
      {status?.environment && (
        <button type="button" className="btn" disabled={busy} onClick={() => void go(() => connect(null))}>Use the Anthropic sign-in on this computer</button>
      )}
      <ul>
        <li>Your messages, the design (with the project name and room names) and pictures of it are sent to Anthropic. Nothing about the design is sent before you write a message.</li>
        <li>An API key is kept in the password store of this computer, not in your projects.</li>
        <li>Everything else in the app keeps working without the internet.</li>
      </ul>
    </form>
  );
}

const SUGGESTIONS = {
  empty: [
    'A one-storey house of 8 × 12 m with 3 bedrooms, 2 bathrooms and a carport, furnished',
    'A small modern house on a 6 × 15 m plot with two floors and a garden at the back',
    'A tropical holiday home with a large terrace and an open kitchen',
  ],
  drawn: ['Furnish all rooms', 'What could be better in this house?', 'Give the outside a modern look with a fitting roof'],
};

function Chat() {
  const { items, busy, thinking, stopping, draft, usage, status, setDraft, send, stop, reset, disconnect, setModel } = useAgent();
  const empty = useProject((s) => !Object.keys(s.snapshot?.document.walls ?? {}).length);
  const working = items.some((i) => i.type === 'tool' && i.state === 'running');
  const log = useRef<HTMLDivElement>(null);
  // Follow the reply, unless the user scrolled up to read.
  const follow = useRef(true);
  const toEnd = () => {
    if (follow.current && log.current) log.current.scrollTop = log.current.scrollHeight;
  };
  useLayoutEffect(toEnd, [items, thinking]);

  const submit = (text: string) => {
    follow.current = true;
    void send(text);
  };
  const signOut = async () => {
    const yes = await ask('Disconnect from Claude, end this chat and delete the API key from this computer? Your design stays as it is.', { title: 'Disconnect', kind: 'info', okLabel: 'Disconnect', cancelLabel: 'Cancel' });
    if (yes) await disconnect();
  };
  const k = (n: number) => (n < 1000 ? String(n) : `${(n / 1000).toFixed(n < 100_000 ? 1 : 0)}k`);

  return (
    <div className="agent" data-testid="agent-chat">
      <div className="agent-head">
        <button className="link" onClick={() => void reset()} disabled={!items.length} title="Forget this conversation. The design stays as it is.">New chat</button>
        <div className="flex-1" />
        <button className="link" onClick={() => void signOut()}>Disconnect</button>
      </div>
      <div className="agent-log" ref={log} role="log" aria-label="Conversation" onScroll={(e) => { const t = e.currentTarget; follow.current = t.scrollHeight - t.scrollTop - t.clientHeight < 40; }}>
        {!items.length && (
          <>
            <p className="m-0 text-[var(--muted)]">{empty ? 'What kind of house do you want? The plot, the rooms and the style help Claude most.' : 'Ask for a change or for advice on this design. Select something to talk about "this".'}</p>
            {SUGGESTIONS[empty ? 'empty' : 'drawn'].map((s) => <button key={s} className="agent-suggest" onClick={() => setDraft(s)}>{s}</button>)}
          </>
        )}
        {items.map((i, n) => <Item key={n} item={i} onGrow={toEnd} />)}
        {busy && thinking && !working && <div className="agent-status"><span className="agent-dot" />{stopping ? 'Stopping…' : 'Thinking…'}</div>}
      </div>
      <div className="agent-foot">
        <SelectionChip />
        <div className="agent-input">
          <textarea
            rows={3} aria-label="Message to Claude" placeholder="Describe a house or a change…" value={draft} onChange={(e) => setDraft(e.target.value)} data-testid="agent-input"
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                if (!busy) submit(draft);
              }
            }}
          />
          <div className="agent-bar">
            <select className="select" aria-label="Model" value={status!.model} disabled={busy} onChange={(e) => void setModel(e.target.value)}>
              {status!.models.map((m) => <option key={m.id} value={m.id}>{m.label} · {m.note}</option>)}
            </select>
            {busy
              ? <button className="agent-send" onClick={() => void stop()} disabled={stopping} title="Stop" aria-label="Stop"><Icon name="stop" /></button>
              : <button className="agent-send" onClick={() => submit(draft)} disabled={!draft.trim()} title="Send (Enter)" aria-label="Send"><Icon name="send" /></button>}
          </div>
        </div>
        <div className="agent-small">
          {usage.output > 0 && <>This chat: {k(usage.input)} tokens read ({Math.round((usage.cached / Math.max(1, usage.input)) * 100)}% from cache), {k(usage.output)} written. </>}
          Claude can make mistakes. Check the design before you use it.
        </div>
      </div>
    </div>
  );
}

/** What "this" means in the message. */
function SelectionChip() {
  const n = useEditor((s) => allSelected(s).length);
  const room = useEditor((s) => s.selection?.type === 'room');
  const type = useEditor((s) => s.selection?.type);
  if (!n && !room) return null;
  return <div className="mb-2"><span className="chip chip-on inline-flex items-center">{n > 1 ? `${n} objects` : `The selected ${type}`} · Claude knows what you selected</span></div>;
}

const WORKING: Record<string, string> = { apply_design: 'Preparing changes', view_design: 'Looking at the design', get_design: 'Reading the design data' };

function Item({ item, onGrow }: { item: ChatItem; onGrow: () => void }) {
  switch (item.type) {
    case 'user':
      return <div className="agent-user">{item.text}</div>;
    case 'text':
      return item.text ? <div className={item.note ? 'agent-note' : ''}><Markdown text={item.text} /></div> : null;
    case 'tool':
      return (
        <div>
          <div className={`agent-tool agent-tool-${item.state}`}>
            {item.state === 'running' ? <span className="agent-dot" /> : <Icon name={item.state === 'ok' ? 'check' : 'cross'} size={14} />}
            <span>{item.state === 'running' ? `${WORKING[item.name] ?? 'Working'}${item.count ? ` (${item.count})` : ''}…` : item.title}{item.state === 'failed' && ' · not possible, Claude was told why'}</span>
          </div>
          {item.picture && <img className="agent-picture" src={item.picture} alt="What Claude saw" onLoad={onGrow} />}
        </div>
      );
    case 'info':
      return <div className="agent-status">{item.text}</div>;
    case 'error':
      return <div className="agent-error" role="alert">{item.text}</div>;
  }
}
