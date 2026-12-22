import { useEditor, type Tool } from '../stores/editor';
import { Icon } from './Icon';
import { MaterialLibrary } from '../features/materials/MaterialLibrary';

const TOOLS: { tool: Tool; label: string; key: string; help: string }[] = [
  { tool: 'select', label: 'Select', key: 'V', help: 'Click to select. Drag a wall to move it, drag its end points to reshape.' },
  { tool: 'wall', label: 'Wall', key: 'W', help: 'Click to place points. Click the first point to close, double-click or Esc to finish.' },
  { tool: 'room', label: 'Room', key: 'R', help: 'Drag to draw a rectangular room. Shared walls are merged automatically.' },
  { tool: 'door', label: 'Door', key: 'D', help: 'Click on a wall to place a door.' },
  { tool: 'window', label: 'Window', key: 'N', help: 'Click on a wall to place a window.' },
  { tool: 'opening', label: 'Opening', key: 'O', help: 'Click on a wall to cut a doorless opening.' },
  { tool: 'column', label: 'Column', key: 'C', help: 'Click to place a 30 × 30 cm column. Edit its size and shape in the properties panel.' },
  { tool: 'stair', label: 'Stair', key: 'S', help: 'Drag in the walking-up direction to draw a stair. Steps are calculated from the floor height.' },
  { tool: 'dimension', label: 'Dimension', key: 'M', help: 'Click two points to add a measured dimension line.' },
  { tool: 'text', label: 'Text', key: 'T', help: 'Click to place a text label, then type the text in the properties panel.' },
  { tool: 'pan', label: 'Pan', key: 'H', help: 'Drag to move the view. You can also hold Space or use the middle mouse button.' },
];

export const TOOL_KEYS: Record<string, Tool> = Object.fromEntries(TOOLS.map((t) => [t.key.toLowerCase(), t.tool]));

export function ToolPalette() {
  const { tool, setTool, wallKind, set, sidebarTab } = useEditor();
  const current = TOOLS.find((t) => t.tool === tool);
  const tabs = (
    <div className="segmented m-2">
      <button className={sidebarTab === 'draw' ? 'on' : ''} onClick={() => set({ sidebarTab: 'draw' })}>Draw</button>
      <button className={sidebarTab === 'materials' ? 'on' : ''} onClick={() => set({ sidebarTab: 'materials' })}>Materials</button>
    </div>
  );
  if (sidebarTab === 'materials') {
    return (
      <aside className="sidebar-left">
        {tabs}
        <MaterialLibrary />
      </aside>
    );
  }
  return (
    <aside className="sidebar-left">
      {tabs}
      <div className="tool-grid">
        {TOOLS.map((t) => (
          <button key={t.tool} className={`tool ${tool === t.tool ? 'tool-on' : ''}`} onClick={() => setTool(t.tool)} title={`${t.label} (${t.key})`} data-testid={`tool-${t.tool}`}>
            <Icon name={t.tool} size={20} />
            <span>{t.label}</span>
          </button>
        ))}
      </div>
      {(tool === 'wall' || tool === 'room') && (
        <div className="px-3 pt-3">
          <div className="panel-title !px-0">Wall type</div>
          <div className="segmented w-full">
            <button className={wallKind === 'exterior' ? 'on' : ''} onClick={() => set({ wallKind: 'exterior' })}>Exterior</button>
            <button className={wallKind === 'interior' ? 'on' : ''} onClick={() => set({ wallKind: 'interior' })}>Interior</button>
          </div>
        </div>
      )}
      {current && <p className="help">{current.help}</p>}
      <div className="flex-1" />
      <button className="tb-btn m-3 justify-center" onClick={() => window.dispatchEvent(new Event('hds:fit-plan'))} title="Zoom the plan to fit everything">
        <Icon name="fit" />Fit plan
      </button>
    </aside>
  );
}
