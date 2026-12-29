// @vitest-environment jsdom
/**
 * Whole-app smoke test: bootstrap from the (mocked) backend, the main areas
 * render, shortcuts work, and a failing area (the 3D view has no WebGL in
 * jsdom) is contained by its error boundary and logged.
 */
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import type { Bootstrap } from '../types/model';
import { FIXTURE, installDom } from './dom';

const bootstrap: Bootstrap = {
  update: { snapshot: structuredClone(FIXTURE), scene: { full: true, upserts: [], removed: [] } },
  recovery: null,
  recent: [],
  appVersion: '0.1.0',
  startupError: null,
};
const backend = {
  bootstrap: vi.fn(async () => structuredClone(bootstrap)),
  logClientError: vi.fn(async () => undefined),
  execute: vi.fn(async () => null),
  reportData: vi.fn(async () => ({ project: '', description: '', unit: 'meters', levels: [], rooms: [], quantities: [], materials: [], totals: { levels: 1, rooms: 0, netArea: 0, grossArea: 0, doors: 0, windows: 0, furniture: 0 } })),
};
vi.mock('../services/backend', () => ({ isTauri: () => true, backend, decodeBinary: () => null }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ ask: async () => true, save: async () => null, open: async () => null }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => ({ setTitle: async () => undefined, onCloseRequested: async () => () => undefined, destroy: async () => undefined }) }));
vi.mock('@tauri-apps/api/app', () => ({ getVersion: async () => '0.1.0' }));
vi.mock('@tauri-apps/api/event', () => ({ listen: async () => () => undefined }));
vi.mock('@tauri-apps/api/webview', () => ({ getCurrentWebview: () => ({ onDragDropEvent: async () => () => undefined }) }));

const { default: App } = await import('../App');
const { useEditor } = await import('../stores/editor');

installDom();
afterEach(cleanup);

const { ErrorBoundary } = await import('../components/ErrorBoundary');

describe('app shell', () => {
  it('starts from the backend and the main areas and shortcuts work', async () => {
    await act(async () => { render(<App />); });
    await waitFor(() => expect(screen.getByTestId('level-select')).toBeTruthy());
    expect(backend.bootstrap).toHaveBeenCalled();
    expect(screen.getByTestId('plan-editor')).toBeTruthy();
    expect(screen.getByTestId('viewport-3d')).toBeTruthy();
    fireEvent.keyDown(window, { key: 'e', metaKey: true });
    expect(useEditor.getState().exportPage).toBe('plans');
    await waitFor(() => expect(screen.getByTestId('export-dialog')).toBeTruthy());
  });

  it('About credits the original author and states the licence', async () => {
    await act(async () => { render(<App />); });
    await waitFor(() => expect(screen.getByTestId('about-open')).toBeTruthy());
    await act(async () => { fireEvent.click(screen.getByTestId('about-open')); });
    const about = screen.getByTestId('about-dialog');
    expect(about.textContent).toContain('Created by Yulian Safarudin');
    expect(about.textContent).toContain('PolyForm Noncommercial License 1.0.0');
    expect(about.textContent).toContain('Version 0.1.0');
    expect(about.textContent).toMatch(/trademarks of Trimble Inc\..*not affiliated/);
    fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByTestId('about-dialog')).toBeNull();
  });

  it('a failing area shows a notice, is logged, and can be retried', async () => {
    const quiet = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    let fail = true;
    const Flaky = () => {
      if (fail) throw new Error('boom');
      return <p>working again</p>;
    };
    render(
      <div>
        <ErrorBoundary area="3D view"><Flaky /></ErrorBoundary>
        <p>other area</p>
      </div>,
    );
    expect(screen.getByTestId('error-3D view').textContent).toContain('The 3D view stopped working.Your project is safe. boom');
    expect(screen.getByText('other area')).toBeTruthy();
    expect(backend.logClientError).toHaveBeenCalledWith(expect.stringContaining('3D view: boom'));
    fail = false;
    fireEvent.click(screen.getByText('Try again'));
    expect(screen.getByText('working again')).toBeTruthy();
    quiet.mockRestore();
  });
});
