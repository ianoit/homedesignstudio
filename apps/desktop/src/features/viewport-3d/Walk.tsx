/**
 * First-person walk: W A S D or the arrow keys to move, drag to look, Shift
 * to hurry. Rules (floors, stairs, walls, doors) are in lib/walk.ts.
 */
import { useEffect, useMemo, useRef } from 'react';
import { useFrame, useThree } from '@react-three/fiber';
import * as THREE from 'three';
import { useProject } from '../../stores/project';
import { useEditor } from '../../stores/editor';
import { useCurrentLevel } from '../../stores/selectors';
import { EYE, buildWalkWorld, keyMove, startInside, startOutside, walkStep, type Walker } from '../../lib/walk';

const SPEED = 1.8;
const MOVE_KEYS = new Set(['KeyW', 'KeyA', 'KeyS', 'KeyD', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'ShiftLeft', 'ShiftRight']);

/** Drives the camera. `onDoors` reports the doors near enough to stand open. */
export function WalkControls({ from, start, onDoors }: { from: 'inside' | 'outside'; start: number; onDoors: (ids: string[]) => void }) {
  const { camera, gl, invalidate } = useThree();
  const snapshot = useProject((s) => s.snapshot);
  const level = useCurrentLevel();
  const world = useMemo(() => (snapshot ? buildWalkWorld(snapshot) : null), [snapshot]);
  const me = useRef<Walker>({ p: [0, 0], feet: 0 });
  const look = useRef({ yaw: 0, pitch: 0 });
  const keys = useRef(new Set<string>());
  const near = useRef('');

  // Take the starting place on entering, and when the start or floor changes.
  useEffect(() => {
    if (!snapshot) return;
    const sel = useEditor.getState().selection;
    const s = (from === 'inside' && level && startInside(snapshot, level.id, sel?.type === 'room' ? sel.key : undefined)) || startOutside(snapshot);
    me.current = { p: s.p, feet: s.feet };
    look.current = { yaw: s.yaw, pitch: 0 };
    invalidate();
  }, [from, start, level?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (e.target instanceof Element && e.target.closest('input,textarea,select')) return;
      if (!MOVE_KEYS.has(e.code) || e.metaKey || e.ctrlKey) return;
      e.preventDefault();
      keys.current.add(e.code);
      invalidate();
    };
    const up = (e: KeyboardEvent) => keys.current.delete(e.code);
    const blur = () => keys.current.clear();
    const el = gl.domElement;
    let last: [number, number] | null = null;
    const pdown = (e: PointerEvent) => {
      last = [e.clientX, e.clientY];
      el.setPointerCapture(e.pointerId);
    };
    const pmove = (e: PointerEvent) => {
      if (!last) return;
      look.current.yaw -= (e.clientX - last[0]) * 0.004;
      look.current.pitch = Math.max(-1.4, Math.min(1.4, look.current.pitch + (e.clientY - last[1]) * 0.004));
      last = [e.clientX, e.clientY];
      invalidate();
    };
    const pup = () => { last = null; };
    window.addEventListener('keydown', down);
    window.addEventListener('keyup', up);
    window.addEventListener('blur', blur);
    el.addEventListener('pointerdown', pdown);
    el.addEventListener('pointermove', pmove);
    el.addEventListener('pointerup', pup);
    return () => {
      window.removeEventListener('keydown', down);
      window.removeEventListener('keyup', up);
      window.removeEventListener('blur', blur);
      el.removeEventListener('pointerdown', pdown);
      el.removeEventListener('pointermove', pmove);
      el.removeEventListener('pointerup', pup);
      onDoors([]);
    };
  }, [gl, invalidate]); // eslint-disable-line react-hooks/exhaustive-deps

  useFrame((_, dt) => {
    if (!world) return;
    const k = keys.current;
    const t = Math.min(dt, 0.05); // the first frame after a pause is long
    const turn = Number(k.has('ArrowRight')) - Number(k.has('ArrowLeft'));
    look.current.yaw += turn * 1.6 * t;
    const move = keyMove(k, look.current.yaw, SPEED * (k.has('ShiftLeft') || k.has('ShiftRight') ? 2.2 : 1) * t);
    if (move[0] || move[1]) me.current = walkStep(world, me.current, move);
    const { p, feet } = me.current;
    // Ease over stair steps instead of jumping.
    const eye = feet + EYE;
    const jump = Math.abs(camera.position.y - eye) > 1.5;
    const y = jump ? eye : THREE.MathUtils.damp(camera.position.y, eye, 12, t);
    camera.position.set(p[0], y, p[1]);
    camera.rotation.set(look.current.pitch, -look.current.yaw, 0, 'YXZ');
    const open = world.doors.filter((d) => Math.abs(d.base - feet) < 1 && Math.hypot(d.at[0] - p[0], d.at[1] - p[1]) < 1.8).map((d) => d.id);
    if (open.join() !== near.current) {
      near.current = open.join();
      onDoors(open);
    }
    if (k.size || Math.abs(y - eye) > 0.002) invalidate();
  });
  return null;
}

/** Hints and starting places while walking. */
export function WalkBar() {
  const { walk, set } = useEditor();
  if (!walk) return null;
  const go = (from: 'inside' | 'outside') => set({ walk: { from, n: walk.n + 1 } });
  return (
    <div className="walk-bar" data-testid="walk-bar">
      <span>Walk with <b>W A S D</b> or arrows, drag to look, <b>Shift</b> to hurry</span>
      <button className="chip" onClick={() => go('inside')} title="Start in the largest room of the current floor">Inside</button>
      <button className="chip" onClick={() => go('outside')} title="Start in the garden in front of the house">Outside</button>
      <button className="chip chip-on" onClick={() => set({ walk: null })} title="Back to the overview (Esc)" data-testid="walk-exit">Leave</button>
    </div>
  );
}
