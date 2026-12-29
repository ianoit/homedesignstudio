/** Start screen, shown when the app opens with an empty, untouched project. */
import { useEditor } from '../../stores/editor';
import { openProject } from '../project/actions';
import { RecentList } from '../project/Recent';

export function Welcome() {
  const { welcome, set, setMode } = useEditor();
  if (!welcome) return null;
  const start = (mode: 'beginner' | 'advanced') => {
    setMode(mode);
    set({ welcome: false, guideStep: 0 });
  };
  return (
    <div className="modal-backdrop">
      <div className="welcome" role="dialog" aria-modal="true" aria-label="Start" data-testid="welcome">
        <h2>Design your house</h2>
        <div className="welcome-cards">
          <button className="welcome-card" onClick={() => start('beginner')} data-testid="welcome-guided">
            <strong>Step by step</strong>
            <span>Give the size of the house and be guided from rooms to roof, furniture and pictures.</span>
          </button>
          <button className="welcome-card" onClick={() => start('advanced')} data-testid="welcome-empty">
            <strong>Empty plan</strong>
            <span>Draw freely with every tool and exact measurements.</span>
          </button>
          <button className="welcome-card welcome-wide" onClick={() => set({ welcome: false, rightTab: 'agent' })} data-testid="welcome-agent">
            <strong>Describe it to Claude</strong>
            <span>Write what kind of house you want and Claude draws it for you. Needs the internet and a Claude account.</span>
          </button>
        </div>
        <div className="flex items-center justify-between">
          <div className="panel-title !px-0">Recent projects</div>
          <button className="btn px-3" onClick={() => void openProject()}>Open file…</button>
        </div>
        <RecentList />
      </div>
    </div>
  );
}
