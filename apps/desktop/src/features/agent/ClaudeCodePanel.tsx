/** The user's own Claude Code, in a terminal beside the design. */
import { useEffect, useRef } from 'react';
import { ask } from '@tauri-apps/plugin-dialog';
import { useAgent } from '../../stores/agent';
import { close, show, start, useTerminal } from './terminal';

export default function ClaudeCodePanel() {
  const { phase, error } = useTerminal();
  const pane = useRef<HTMLDivElement>(null);
  useEffect(() => show(pane.current!), []);

  const restart = async () => {
    const yes = phase !== 'running' || await ask('End this conversation and start Claude Code again? Your design stays as it is.', { title: 'Restart Claude Code', kind: 'info', okLabel: 'Restart', cancelLabel: 'Cancel' });
    if (yes) void start();
  };
  const leave = async () => {
    const yes = await ask('Close Claude Code in this app? Your design stays as it is, and you stay signed in to Claude Code.', { title: 'Close Claude Code', kind: 'info', okLabel: 'Close', cancelLabel: 'Cancel' });
    if (!yes) return;
    close();
    await useAgent.getState().disconnect();
  };

  return (
    <div className="agent" data-testid="claude-code">
      <div className="agent-head">
        <button className="link" onClick={() => void restart()}>Restart</button>
        <div className="flex-1" />
        <button className="link" onClick={() => void leave()}>Close</button>
      </div>
      {phase === 'ended' && (
        <div className={error ? 'agent-error m-3' : 'agent-status px-3 py-2'} role={error ? 'alert' : 'status'}>
          {error ?? 'Claude Code has ended.'} <button className="link" onClick={() => void start()}>Start again</button>
        </div>
      )}
      <div className="terminal-pane" ref={pane} />
    </div>
  );
}
