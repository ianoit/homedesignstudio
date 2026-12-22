import { useMemo } from 'react';
import { useEditor } from './editor';
import { useProject } from './project';
import type { Level, Room, Wall } from '../types/model';

/** Current level, falling back to the first level if the stored id is stale. */
export function useCurrentLevel(): Level | null {
  const levels = useProject((s) => s.snapshot?.document.levels);
  const id = useEditor((s) => s.levelId);
  return useMemo(() => levels?.find((l) => l.id === id) ?? levels?.[0] ?? null, [levels, id]);
}

export function useLevelWalls(levelId: string | undefined): Wall[] {
  const walls = useProject((s) => s.snapshot?.document.walls);
  return useMemo(() => (walls && levelId ? Object.values(walls).filter((w) => w.level === levelId) : []), [walls, levelId]);
}

export function useLevelRooms(levelId: string | undefined): Room[] {
  const rooms = useProject((s) => s.snapshot?.rooms);
  return useMemo(() => (rooms && levelId ? rooms.filter((r) => r.level === levelId) : []), [rooms, levelId]);
}
