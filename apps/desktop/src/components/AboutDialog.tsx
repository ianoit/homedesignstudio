/** About: version, the original author (credit required by the licence) and licence terms. */
import { useEffect, useState } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import { isTauri } from '../services/backend';

export const AUTHOR = 'Yulian Safarudin';
export const LICENSE_NAME = 'PolyForm Noncommercial License 1.0.0';
export const LICENSE_URL = 'https://polyformproject.org/licenses/noncommercial/1.0.0';

export function AboutDialog({ onClose }: { onClose: () => void }) {
  const [version, setVersion] = useState<string | null>(null);
  useEffect(() => {
    if (isTauri()) getVersion().then(setVersion, () => setVersion(null));
    const k = (e: KeyboardEvent) => e.key === 'Escape' && onClose();
    window.addEventListener('keydown', k);
    return () => window.removeEventListener('keydown', k);
  }, [onClose]);
  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="about" role="dialog" aria-modal="true" aria-label="About Home Design Studio" data-testid="about-dialog">
        <button className="modal-close" onClick={onClose} aria-label="Close">×</button>
        <div className="logo about-logo">H</div>
        <h3>Home Design Studio</h3>
        {version && <p className="about-muted">Version {version}</p>}
        <p>Created by <strong>{AUTHOR}</strong>.</p>
        <p className="about-muted">
          Licensed under the {LICENSE_NAME}: free to use, share and change for
          non-commercial purposes, keeping this credit and the licence with
          every copy and every work based on it. Commercial use needs the
          author&apos;s written permission.
        </p>
        <p className="about-muted">
          The full licence (LICENSE.md) and the licences of the open-source
          components used (THIRD_PARTY_NOTICES.md) are installed with the app.
        </p>
        <p className="about-muted">
          SketchUp and 3D Warehouse are trademarks of Trimble Inc. Home Design
          Studio is not affiliated with or endorsed by Trimble.
        </p>
        <p className="about-muted">Designs are concepts, not certified construction documents.</p>
      </div>
    </div>
  );
}
