/** Minimal inline icon set (stroke icons, 24x24 grid). */
const PATHS: Record<string, string> = {
  file: 'M6 3h8l4 4v14H6z M14 3v4h4',
  folder: 'M3 6h6l2 2h10v11H3z',
  save: 'M5 3h12l2 2v16H5z M8 3v6h8V3 M8 21v-7h8v7',
  undo: 'M9 7 4 12l5 5 M4 12h11a5 5 0 0 1 0 10h-2',
  redo: 'M15 7l5 5-5 5 M20 12H9a5 5 0 0 0 0 10h2',
  plus: 'M12 5v14 M5 12h14',
  trash: 'M4 7h16 M9 7V4h6v3 M6 7l1 14h10l1-14',
  select: 'M5 3l14 8-6 2-2 6z',
  wall: 'M3 18h18 M3 18V8h6v10 M9 8h12v10',
  room: 'M4 4h16v16H4z',
  door: 'M5 21V3h10v18 M5 21h14 M12 12h.01',
  window: 'M4 4h16v16H4z M12 4v16 M4 12h16',
  opening: 'M4 21V4h16v17 M8 21V9h8v12',
  pan: 'M12 3v18 M3 12h18 M12 3l-3 3 M12 3l3 3 M12 21l-3-3 M12 21l3-3 M3 12l3-3 M3 12l3 3 M21 12l-3-3 M21 12l-3 3',
  stair: 'M3 20h5v-4h4v-4h4V8h5',
  column: 'M8 3h8v18H8z M6 3h12 M6 21h12',
  dimension: 'M4 8v8 M20 8v8 M4 12h16 M7 9l-3 3 3 3 M17 9l3 3-3 3',
  text: 'M5 6V4h14v2 M12 4v16 M9 20h6',
  fit: 'M4 9V4h5 M20 9V4h-5 M4 15v5h5 M20 15v5h-5',
  roof: 'M2 12 12 4l10 8 M5 10v10h14V10',
  balcony: 'M3 13h18 M3 13v7 M21 13v7 M3 20h18 M7 13v7 M11 13v7 M15 13v7 M6 13V4h12v9',
  garageDoor: 'M3 21V9l9-5 9 5v12 M6 21V11h12v10 M6 14h12 M6 17h12',
  facade: 'M3 21h18 M5 21V8l7-4 7 4v13 M9 21v-6h6v6 M8 10h2 M14 10h2',
  fence: 'M4 20V7l1.5-2L7 7v13 M10.5 20V7L12 5l1.5 2v13 M17 20V7l1.5-2L20 7v13 M2 10h20 M2 16h20',
  canopy: 'M3 3v18 M3 6l18 4 M3 8l18 4 M19 12v9',
  pergola: 'M2 7h20 M2 10h20 M5 7v14 M19 7v14 M8 4v6 M12 4v6 M16 4v6',
  furniture: 'M4 18v-6a2 2 0 0 1 2-2h12a2 2 0 0 1 2 2v6z M6 18v2 M18 18v2 M6 10V7a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v3',
  rotate: 'M20 12a8 8 0 1 1-2.6-5.9 M20 4v5h-5',
  duplicate: 'M9 9h11v11H9z M5 15V4h11',
  search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14z M20 20l-4-4',
  chat: 'M4 5h16v11H11l-5 4v-4H4z M8 9h8 M8 12h5',
  send: 'M12 19V5 M6 11l6-6 6 6',
  stop: 'M7 7h10v10H7z',
  check: 'M5 12l5 5 9-10',
  cross: 'M6 6l12 12 M18 6 6 18',
  light: 'M9 18h6 M10 21h4 M12 3a6 6 0 0 0-3.5 10.9V16h7v-2.1A6 6 0 0 0 12 3z',
};

export function Icon({ name, size = 16 }: { name: keyof typeof PATHS | string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={PATHS[name]} />
    </svg>
  );
}
