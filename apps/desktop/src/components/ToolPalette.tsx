import { useEditor, type Tool } from '../stores/editor';
import { Icon } from './Icon';
import { MaterialLibrary } from '../features/materials/MaterialLibrary';
import { useProject } from '../stores/project';
import { useCurrentLevel } from '../stores/selectors';
import { FENCE_STYLES, ROOF_SHAPES, type FenceStyle, type RoofShape } from '../types/model';
import { FurnitureLibrary } from '../features/furniture/FurnitureLibrary';
import { AssetLibrary } from '../features/assets/AssetLibrary';
import { Guide } from '../features/guide/Guide';
import { useState } from 'react';

const TOOLS: { tool: Tool; label: string; key: string; help: string }[] = [
  { tool: 'select', label: 'Select', key: 'V', help: 'Click to select. Drag to move, drag wall ends to reshape. Shift-click or drag a box to select several.' },
  { tool: 'wall', label: 'Wall', key: 'W', help: 'Click to place points. Click the first point to close, double-click or Esc to finish.' },
  { tool: 'room', label: 'Room', key: 'R', help: 'Drag to draw a rectangular room. Shared walls are merged automatically.' },
  { tool: 'door', label: 'Door', key: 'D', help: 'Click on a wall to place a door.' },
  { tool: 'window', label: 'Window', key: 'N', help: 'Click on a wall to place a window.' },
  { tool: 'opening', label: 'Opening', key: 'O', help: 'Click on a wall to cut a doorless opening.' },
  { tool: 'garageDoor', label: 'Garage', key: 'G', help: 'Click on a wall to place a 2.5 m sectional garage door.' },
  { tool: 'column', label: 'Column', key: 'C', help: 'Click to place a 30 × 30 cm column. Edit its size and shape in the properties panel.' },
  { tool: 'stair', label: 'Stair', key: 'S', help: 'Drag in the walking-up direction to draw a stair. Steps are calculated from the floor height.' },
  { tool: 'roof', label: 'Roof', key: 'F', help: 'Drag a rectangle to place a roof on top of this floor, or use Auto roof to fit it over the exterior walls.' },
  { tool: 'balcony', label: 'Balcony', key: 'B', help: 'Drag a rectangle outside the walls. Railings are added on every edge that is not against a wall.' },
  { tool: 'fence', label: 'Fence', key: 'E', help: 'Click to place fence points. Double-click, press Enter or right-click to finish; Esc cancels.' },
  { tool: 'canopy', label: 'Canopy', key: 'K', help: 'Drag a rectangle in front of a door or window. The canopy slopes away from the wall side (the top edge before rotating).' },
  { tool: 'pergola', label: 'Pergola', key: 'P', help: 'Drag a rectangle to place a pergola with posts, beams and rafters.' },
  { tool: 'dimension', label: 'Dimension', key: 'M', help: 'Click two points to add a measured dimension line.' },
  { tool: 'text', label: 'Text', key: 'T', help: 'Click to place a text label, then type the text in the properties panel.' },
  { tool: 'pan', label: 'Pan', key: 'H', help: 'Drag to move the view. You can also hold Space or use the middle mouse button.' },
];

export const TOOL_KEYS: Record<string, Tool> = Object.fromEntries(TOOLS.map((t) => [t.key.toLowerCase(), t.tool]));

export function ToolPalette() {
  const { tool, setTool, wallKind, set, sidebarTab, balconyKind, select, fenceStyle, furnitureSource, roofDraw, roofShape, mode } = useEditor();
  const run = useProject((s) => s.run);
  const level = useCurrentLevel();
  const [autoShape, setAutoShape] = useState<RoofShape>('gable');
  const autoRoof = async () => {
    if (!level) return;
    const before = new Set(Object.keys(useProject.getState().snapshot?.document.roofs ?? {}));
    if (await run({ type: 'autoRoof', level: level.id, shape: autoShape })) {
      const added = Object.keys(useProject.getState().snapshot!.document.roofs).find((id) => !before.has(id));
      if (added) {
        select({ type: 'roof', id: added });
        setTool('select');
      }
    }
  };
  if (mode === 'beginner') return <Guide />;
  const current = TOOLS.find((t) => t.tool === tool);
  const tabs = (
    <div className="segmented segmented-fill m-2">
      <button className={sidebarTab === 'draw' ? 'on' : ''} onClick={() => set({ sidebarTab: 'draw' })}>Draw</button>
      <button className={sidebarTab === 'furniture' ? 'on' : ''} onClick={() => set({ sidebarTab: 'furniture' })} data-testid="tab-furniture">Furniture</button>
      <button className={sidebarTab === 'materials' ? 'on' : ''} onClick={() => set({ sidebarTab: 'materials' })}>Materials</button>
    </div>
  );
  if (sidebarTab === 'furniture') {
    return (
      <aside className="sidebar-left">
        {tabs}
        <div className="segmented segmented-fill mx-2 mb-2">
          <button className={furnitureSource === 'catalog' ? 'on' : ''} onClick={() => set({ furnitureSource: 'catalog' })} data-testid="source-catalog">Built-in</button>
          <button className={furnitureSource === 'library' ? 'on' : ''} onClick={() => set({ furnitureSource: 'library' })} data-testid="source-library">My models</button>
        </div>
        {furnitureSource === 'library' ? <AssetLibrary /> : <FurnitureLibrary />}
      </aside>
    );
  }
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
      {tool === 'roof' && (
        <div className="px-3 pt-3">
          <div className="panel-title !px-0">Auto roof</div>
          <select className="select w-full" value={autoShape} onChange={(e) => setAutoShape(e.target.value as RoofShape)} data-testid="auto-roof-shape">
            {ROOF_SHAPES.map((s) => <option key={s.shape} value={s.shape}>{s.label}</option>)}
          </select>
          <button className="tb-btn mt-2 w-full justify-center" onClick={autoRoof} data-testid="auto-roof" title="Fit a roof over the exterior walls of this floor">
            <Icon name="roof" />Auto roof on {level?.name ?? 'floor'}
          </button>
          <div className="panel-title !px-0">Draw by hand</div>
          <div className="segmented segmented-fill w-full">
            <button className={roofDraw === 'rectangle' ? 'on' : ''} onClick={() => set({ roofDraw: 'rectangle' })}>Rectangle</button>
            <button className={roofDraw === 'outline' ? 'on' : ''} onClick={() => set({ roofDraw: 'outline' })} data-testid="roof-outline">Any shape</button>
          </div>
          {roofDraw === 'outline' && (
            <>
              <select className="select mt-2 w-full" value={roofShape} onChange={(e) => set({ roofShape: e.target.value as 'hip' })} aria-label="Roof shape" data-testid="roof-outline-shape">
                <option value="hip">Hip</option>
                <option value="flat">Flat</option>
                <option value="shed">Shed</option>
              </select>
              <p className="help !px-0">Click the corners along the outer walls. Click the first corner again, press Enter or right-click to finish.</p>
            </>
          )}
        </div>
      )}
      {tool === 'balcony' && (
        <div className="px-3 pt-3">
          <div className="panel-title !px-0">Type</div>
          <div className="segmented w-full">
            <button className={balconyKind === 'balcony' ? 'on' : ''} onClick={() => set({ balconyKind: 'balcony' })}>Balcony</button>
            <button className={balconyKind === 'terrace' ? 'on' : ''} onClick={() => set({ balconyKind: 'terrace' })}>Terrace</button>
          </div>
        </div>
      )}
      {tool === 'fence' && (
        <div className="px-3 pt-3">
          <div className="panel-title !px-0">Fence style</div>
          <select className="select w-full" value={fenceStyle} onChange={(e) => set({ fenceStyle: e.target.value as FenceStyle })} data-testid="fence-style">
            {FENCE_STYLES.map((s) => <option key={s.style} value={s.style}>{s.label}</option>)}
          </select>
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
