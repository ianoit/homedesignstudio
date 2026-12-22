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
};

export function Icon({ name, size = 16 }: { name: keyof typeof PATHS | string; size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d={PATHS[name]} />
    </svg>
  );
}
