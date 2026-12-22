/** The 2D pane: floor plan or an exterior elevation, with a view switcher. */
import { useEditor, type PlanView } from '../../stores/editor';
import { ElevationView } from './ElevationView';
import { PlanEditor } from './PlanEditor';

const VIEWS: { v: PlanView; label: string; title: string }[] = [
  { v: 'plan', label: 'Plan', title: 'Floor plan of the current floor' },
  { v: 'front', label: 'Front', title: 'Front elevation (seen from the bottom of the plan)' },
  { v: 'back', label: 'Back', title: 'Back elevation (seen from the top of the plan)' },
  { v: 'left', label: 'Left', title: 'Left elevation (seen from the left of the plan)' },
  { v: 'right', label: 'Right', title: 'Right elevation (seen from the right of the plan)' },
];

export function DrawingPane() {
  const planView = useEditor((s) => s.planView);
  const set = useEditor((s) => s.set);
  return (
    <>
      {planView === 'plan' ? <PlanEditor /> : <ElevationView view={planView} />}
      <div className="absolute left-1/2 top-2 -translate-x-1/2 segmented shadow-sm" data-testid="plan-view-switch">
        {VIEWS.map((x) => (
          <button key={x.v} className={planView === x.v ? 'on' : ''} title={x.title} onClick={() => set({ planView: x.v })}>
            {x.label}
          </button>
        ))}
      </div>
    </>
  );
}
