/**
 * Export flows: ask where to save, render what only the UI can render
 * (3D pictures, elevations, texture images, PNG plans), hand the rest to
 * Rust (crates/hds-export) and report the result.
 */
import { save } from '@tauri-apps/plugin-dialog';
import { backend } from '../../services/backend';
import { useProject } from '../../stores/project';
import { useEditor } from '../../stores/editor';
import type { ElevationFrame, ExportReport, LevelId, ModelOptions, PlanExportOptions, PlanOptions, PresentationOptions, RenderPreset, ReportTable, SavedView, SheetOptions } from '../../types/model';
import { PRESETS } from '../../lib/render';
import { ELEV_SIDES, type ElevSide } from '../../lib/elevation';
import { blobBytes, currentCamera, nextFrames, patternKeys, patternPng, render3D, renderElevation, viewportHandle, type CameraSpec } from '../../lib/capture';

/** Today's date as printed in title blocks. */
export const today = () => new Date().toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });

const projectName = () => useProject.getState().snapshot?.document.meta.name || 'House';
const safeName = (s: string) => s.replace(/[\\/:*?"<>|]/g, '-').trim() || 'export';

async function choose(defaultName: string, name: string, extensions: string[]): Promise<string | null> {
  const path = await save({ defaultPath: safeName(defaultName), filters: [{ name, extensions }] });
  return typeof path === 'string' ? path : null;
}

function done(r: ExportReport, what: string) {
  const p = useProject.getState();
  const n = r.files.length;
  p.notify(n === 1 ? `${what} saved.` : `${what} saved (${n} files).`, 'info');
  for (const w of r.warnings) p.notify(w, 'info');
}

/** Run an export, turning errors into a toast. Returns whether it finished. */
export async function guarded(f: () => Promise<boolean | void>): Promise<boolean> {
  try {
    return (await f()) !== false;
  } catch (e) {
    useProject.getState().notify((e as Error).message);
    return false;
  }
}

const withSuffix = (path: string, suffix: string) => path.replace(/(\.[^./\\]+)?$/, (ext) => ` - ${safeName(suffix)}${ext}`);

/** An SVG sheet as a picture at `dpi` (paper size in millimetres). */
export async function svgToImage(svg: string, widthMm: number, heightMm: number, dpi: number, type: 'image/png' | 'image/jpeg' = 'image/png'): Promise<Uint8Array> {
  let px = (mm: number) => Math.round((mm / 25.4) * dpi);
  // Keep within what every webview can allocate (about 60 megapixels).
  const limit = 60e6;
  if (px(widthMm) * px(heightMm) > limit) {
    const k = Math.sqrt(limit / (px(widthMm) * px(heightMm)));
    const d = dpi * k;
    px = (mm: number) => Math.round((mm / 25.4) * d);
  }
  const url = URL.createObjectURL(new Blob([svg], { type: 'image/svg+xml' }));
  try {
    const img = new Image();
    img.src = url;
    await img.decode();
    const canvas = document.createElement('canvas');
    canvas.width = px(widthMm);
    canvas.height = px(heightMm);
    const ctx = canvas.getContext('2d')!;
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, canvas.width, canvas.height);
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const blob = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not make the picture.'))), type, 0.9));
    return blobBytes(blob);
  } finally {
    URL.revokeObjectURL(url);
  }
}

export type PlanFormat = PlanExportOptions['format'] | 'png';

export async function exportPlans(format: PlanFormat, levels: LevelId[], plan: PlanOptions, sheet: SheetOptions, dpi = 200): Promise<boolean> {
  return guarded(async () => {
    if (!levels.length) throw new Error('Choose at least one floor to export.');
    const name = `${projectName()} - plans`;
    if (format === 'png') {
      const path = await choose(`${name}.png`, 'PNG image', ['png']);
      if (!path) return false;
      const doc = useProject.getState().snapshot!.document;
      const warnings: string[] = [];
      const files: string[] = [];
      for (const id of levels) {
        const s = await backend.planSvg(id, plan, sheet, today());
        warnings.push(...s.warnings);
        const target = levels.length > 1 ? withSuffix(path, doc.levels.find((l) => l.id === id)?.name ?? 'floor') : path;
        files.push(await backend.writeExportFile(target, await svgToImage(s.svg, s.width, s.height, dpi)));
      }
      done({ files, warnings }, 'Floor plans');
      return true;
    }
    const ext = format === 'pdf' ? 'pdf' : format === 'svg' ? 'svg' : 'dxf';
    const label = format === 'pdf' ? 'PDF document' : format === 'svg' ? 'SVG drawing' : 'DXF drawing (CAD)';
    const path = await choose(`${name}.${ext}`, label, [ext]);
    if (!path) return false;
    done(await backend.exportPlans({ levels, format, plan, sheet }, path, today()), 'Floor plans');
    return true;
  });
}

/** Make sure the 3D view is open (pictures are rendered from its scene). */
async function ensure3D() {
  if (viewportHandle()) return;
  const ed = useEditor.getState();
  if (ed.viewMode === '2d') ed.setViewMode('split');
  for (let i = 0; i < 120 && !viewportHandle(); i++) await nextFrames(1);
  if (!viewportHandle()) throw new Error('The 3D view could not be opened to render pictures.');
}

/**
 * Prepare the 3D view for a picture (no gizmos or grid, the chosen quality
 * and the view's own time of day), run `f`, then put everything back.
 */
export async function withCapture<T>(preset: RenderPreset, view: SavedView | null, f: () => Promise<T>): Promise<T> {
  await ensure3D();
  const ed = useEditor.getState();
  const prev = { capturing: ed.capturing, presetOverride: ed.presetOverride, activeView: ed.activeView };
  ed.set({ capturing: true, presetOverride: preset, activeView: view ? (view.time != null ? view.id : null) : ed.activeView });
  try {
    // State → props → effects (sky light map) → a frame.
    await nextFrames(4);
    return await f();
  } finally {
    useEditor.getState().set(prev);
  }
}

export const viewCamera = (v: SavedView): CameraSpec => ({ position: v.position, target: v.target, fov: v.fov });

export interface PictureOptions {
  width: number;
  height: number;
  /** Saved view, or null for the current 3D view. */
  view: SavedView | null;
  preset: RenderPreset;
  format: 'png' | 'jpeg';
}

export async function exportPicture(o: PictureOptions): Promise<boolean> {
  return guarded(async () => {
    const name = `${projectName()} - ${o.view?.name ?? '3D view'}.${o.format === 'png' ? 'png' : 'jpg'}`;
    const path = await choose(name, o.format === 'png' ? 'PNG image' : 'JPEG image', o.format === 'png' ? ['png'] : ['jpg', 'jpeg']);
    if (!path) return false;
    const blob = await withCapture(o.preset, o.view, () =>
      render3D({ width: o.width, height: o.height, camera: o.view ? viewCamera(o.view) : undefined, aoSamples: PRESETS[o.preset].aoSamples, type: o.format === 'png' ? 'image/png' : 'image/jpeg' }),
    );
    const file = await backend.writeExportFile(path, await blobBytes(blob));
    done({ files: [file], warnings: [] }, 'Picture');
    return true;
  });
}

/** Render the visible elevations and stage them as `elevation:<side>`. */
async function stageElevations(sides: ElevSide[], pxPerM: number): Promise<ElevationFrame[]> {
  const { scene, snapshot } = useProject.getState();
  const entries = Array.from(scene.values());
  const frames: ElevationFrame[] = [];
  for (const side of sides) {
    const r = await renderElevation(side, entries, snapshot!.document, pxPerM);
    if (!r) continue;
    await backend.stageBlob(`elevation:${side}`, await blobBytes(r.blob));
    frames.push(r.frame);
  }
  if (!frames.length) throw new Error('Draw some walls first: there is no building to show in elevation.');
  return frames;
}

export async function exportElevations(format: 'pdf' | 'png', side: ElevSide, sheet: SheetOptions, pxPerM: number): Promise<boolean> {
  return guarded(async () => {
    const name = `${projectName()} - elevations`;
    if (format === 'png') {
      const path = await choose(`${projectName()} - ${side} elevation.png`, 'PNG image', ['png']);
      if (!path) return false;
      const { scene, snapshot } = useProject.getState();
      const r = await renderElevation(side, Array.from(scene.values()), snapshot!.document, pxPerM);
      if (!r) throw new Error('Draw some walls first: there is no building to show in elevation.');
      // The elevation renderer makes JPEGs; re-encode as PNG for lossless output.
      const png = await reencode(r.blob, 'image/png');
      done({ files: [await backend.writeExportFile(path, png)], warnings: [] }, 'Elevation');
      return true;
    }
    const path = await choose(`${name}.pdf`, 'PDF document', ['pdf']);
    if (!path) return false;
    await backend.clearStaged();
    const frames = await stageElevations(ELEV_SIDES, pxPerM);
    done(await backend.exportElevations(frames, sheet, path, today()), 'Elevations');
    return true;
  });
}

async function reencode(blob: Blob, type: string): Promise<Uint8Array> {
  const bmp = await createImageBitmap(blob);
  const canvas = document.createElement('canvas');
  canvas.width = bmp.width;
  canvas.height = bmp.height;
  canvas.getContext('2d')!.drawImage(bmp, 0, 0);
  const out = await new Promise<Blob>((resolve, reject) => canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Could not encode the picture.'))), type));
  return blobBytes(out);
}

const MODEL_EXT: Record<ModelOptions['format'], [string, string]> = {
  glb: ['glb', 'glTF binary'],
  gltf: ['gltf', 'glTF'],
  obj: ['obj', 'Wavefront OBJ'],
  stl: ['stl', 'STL (3D printing)'],
};

export async function exportModel(o: ModelOptions): Promise<boolean> {
  return guarded(async () => {
    const [ext, label] = MODEL_EXT[o.format];
    const path = await choose(`${projectName()}.${ext}`, label, [ext]);
    if (!path) return false;
    await backend.clearStaged();
    if (o.format !== 'stl') {
      // The built-in patterns are drawn here; send them along as PNGs.
      const { scene, snapshot } = useProject.getState();
      for (const key of patternKeys(Array.from(scene.values()), snapshot!.document)) {
        await backend.stageBlob(`pattern:${key}`, await patternPng(key));
      }
    }
    done(await backend.exportModel(o, path), '3D model');
    return true;
  });
}

export async function exportReport(table: ReportTable | null, sheet: SheetOptions): Promise<boolean> {
  return guarded(async () => {
    const base = `${projectName()} - ${table ?? 'schedules'}`;
    const path = table ? await choose(`${base}.csv`, 'CSV table', ['csv']) : await choose(`${base}.pdf`, 'PDF document', ['pdf']);
    if (!path) return false;
    done(await backend.exportReport(table, sheet, path, today()), table ? 'Table' : 'Report');
    return true;
  });
}

export interface PresentationChoice {
  options: PresentationOptions;
  /** Saved views to show (in order); `current` adds the 3D view as it is now. */
  views: SavedView[];
  current: boolean;
  preset: RenderPreset;
}

export async function exportPresentation(c: PresentationChoice): Promise<boolean> {
  return guarded(async () => {
    const path = await choose(`${projectName()} - presentation.pdf`, 'PDF document', ['pdf']);
    if (!path) return false;
    await backend.clearStaged();
    const pictures: { title: string; key: string }[] = [];
    const shots: { title: string; view: SavedView | null }[] = [
      ...(c.current ? [{ title: '3D view', view: null }] : []),
      ...c.views.map((v) => ({ title: v.name, view: v })),
    ];
    if (shots.length) {
      const start = currentCamera();
      for (const [i, s] of shots.entries()) {
        const blob = await withCapture(c.preset, s.view, () =>
          render3D({ width: 2400, height: 1500, camera: s.view ? viewCamera(s.view) : start ?? undefined, aoSamples: PRESETS[c.preset].aoSamples }),
        );
        const key = `picture:${i}`;
        await backend.stageBlob(key, await blobBytes(blob));
        pictures.push({ title: s.title, key });
      }
    }
    const frames = c.options.elevations ? await stageElevations(ELEV_SIDES, 120) : [];
    done(await backend.exportPresentation(c.options, pictures, frames, path, today()), 'Presentation');
    return true;
  });
}
