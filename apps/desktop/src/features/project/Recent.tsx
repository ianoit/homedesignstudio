/** Recently opened projects: the list on the start screen and in the toolbar. */
import { useEffect, useRef, useState } from 'react';
import { backend } from '../../services/backend';
import { useProject } from '../../stores/project';
import type { RecentEntry } from '../../types/generated';
import { openProjectPath } from './actions';

/** Loads the list each time it is shown (files that are gone are left out by the backend). */
function RecentList({ onOpen }: { onOpen?: () => void }) {
  const [items, setItems] = useState<RecentEntry[] | null>(null);
  useEffect(() => {
    let live = true;
    backend.recentProjects().then(
      (r) => live && setItems(r),
      (e: Error) => {
        useProject.getState().notify(e.message);
        if (live) setItems([]);
      },
    );
    return () => {
      live = false;
    };
  }, []);
  if (!items) return null;
  if (!items.length) return <p className="guide-note">No recent projects yet.</p>;
  return (
    <div className="recent-list">
      {items.map((r) => (
        <button key={r.path} className="recent-row" title={r.path} data-testid="recent-item"
          onClick={() => {
            onOpen?.();
            void openProjectPath(r.path);
          }}>
          <span>{r.name}</span>
          <small>{new Date(r.openedUnix * 1000).toLocaleDateString()} · {r.path}</small>
        </button>
      ))}
    </div>
  );
}

export function RecentMenu() {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: PointerEvent) => !box.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: KeyboardEvent) => e.key === 'Escape' && setOpen(false);
    window.addEventListener('pointerdown', away);
    window.addEventListener('keydown', esc);
    return () => {
      window.removeEventListener('pointerdown', away);
      window.removeEventListener('keydown', esc);
    };
  }, [open]);
  return (
    <div className="relative" ref={box}>
      <button className="tb-btn" onClick={() => setOpen(!open)} aria-expanded={open} title="Recently opened projects" data-testid="recent-open">Recent ▾</button>
      {open && <div className="popover recent-menu"><RecentList onOpen={() => setOpen(false)} /></div>}
    </div>
  );
}

export { RecentList };
