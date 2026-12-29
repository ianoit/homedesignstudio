/** Draws the pictures the Claude agent asks for, without touching the visible views. */
import { backend } from '../../services/backend';
import { useProject } from '../../stores/project';
import { blobBytes, renderElevation, renderOverview } from '../../lib/capture';
import { loadAssetTextures } from '../../lib/assetTextures';
import type { PictureRequest } from '../../types/model';
import { svgToImage, today } from '../export/actions';

/** Large enough to read labels, small enough to keep the cost of a picture low. */
const WIDTH = 1200, HEIGHT = 850;

export async function agentPicture(r: PictureRequest): Promise<Uint8Array> {
  const { snapshot, scene } = useProject.getState();
  if (!snapshot) throw new Error('no project is open');
  const doc = snapshot.document;
  if (r.view === 'plan') {
    const plan = { furniture: true, roomNames: true, roomAreas: true, dimensions: true, annotations: true, roofs: false, site: true, colour: true };
    const s = await backend.planSvg(r.level, plan, { paper: 'a4', landscape: true, scale: 0, titleBlock: false }, today());
    return svgToImage(s.svg, s.width, s.height, (WIDTH / s.width) * 25.4, 'image/jpeg');
  }
  await loadAssetTextures(Object.values(doc.materials).map((m) => m.texture));
  const entries = [...scene.values()];
  let blob: Blob | null;
  if (r.view === 'aerial') blob = await renderOverview({ view: 'aerial' }, entries, doc, WIDTH, HEIGHT);
  else if (r.view === 'cutaway') blob = await renderOverview({ view: 'cutaway', level: r.level }, entries, doc, WIDTH, HEIGHT);
  else if (r.view === 'interior') {
    if (!r.from || !r.to) throw new Error('no viewpoint given');
    blob = await renderOverview({ view: 'interior', level: r.level, from: r.from, to: r.to }, entries, doc, WIDTH, HEIGHT);
  } else blob = (await renderElevation(r.view, entries, doc, 100, WIDTH))?.blob ?? null;
  if (!blob) throw new Error('there is nothing to see yet');
  return blobBytes(blob);
}
