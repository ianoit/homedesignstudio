import { useEffect, useState, type ReactNode } from 'react';
import type { LengthUnit } from '../types/model';
import { useEditor } from '../stores/editor';
import { parseLength, toUnit, unitSuffix } from '../lib/units';

/** Length input: shows the display unit, accepts "350 cm" etc., commits on Enter/blur. */
export function LengthField({ label, value, unit, onCommit, hint }: {
  label: string; value: number; unit: LengthUnit; onCommit: (m: number) => void; hint?: string;
}) {
  const shown = String(Number(toUnit(value, unit).toFixed(unit === 'meters' ? 3 : unit === 'centimeters' ? 1 : 0)));
  const [text, setText] = useState(shown);
  useEffect(() => setText(shown), [shown]);
  const commit = () => {
    const m = parseLength(text, unit);
    if (m === null || Math.abs(m - value) < 1e-9) {
      setText(shown);
      return;
    }
    onCommit(m);
  };
  return (
    <Row label={label} hint={hint}>
      <div className="field">
        <input
          value={text}
          onChange={(e) => setText(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === 'Enter') (e.target as HTMLInputElement).blur();
            if (e.key === 'Escape') { setText(shown); (e.target as HTMLInputElement).blur(); }
          }}
        />
        <span className="field-suffix">{unitSuffix(unit)}</span>
      </div>
    </Row>
  );
}

export function TextField({ label, value, onCommit, autoFocus }: { label: string; value: string; onCommit: (v: string) => void; autoFocus?: boolean }) {
  const [text, setText] = useState(value);
  useEffect(() => setText(value), [value]);
  return (
    <Row label={label}>
      <div className="field">
        <input
          data-autofocus={autoFocus ? '' : undefined}
          value={text}
          onChange={(e) => setText(e.target.value)}
          onBlur={() => text.trim() && text !== value ? onCommit(text.trim()) : setText(value)}
          onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()}
        />
      </div>
    </Row>
  );
}

export function SelectField<T extends string>({ label, value, options, onChange }: {
  label: string; value: T; options: { value: T; label: string }[]; onChange: (v: T) => void;
}) {
  return (
    <Row label={label}>
      <select className="select" value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
    </Row>
  );
}

export function Toggle({ label, value, onChange }: { label: string; value: boolean; onChange: (v: boolean) => void }) {
  return (
    <Row label={label}>
      <button className={`switch ${value ? 'switch-on' : ''}`} role="switch" aria-checked={value} onClick={() => onChange(!value)}>
        <span />
      </button>
    </Row>
  );
}

export function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="prop-row" title={hint}>
      <span className="prop-label">{label}</span>
      {children}
    </label>
  );
}

/** Plain number input (degrees, counts). Commits on Enter/blur. */
export function NumberField({ label, value, suffix, onCommit }: { label: string; value: number; suffix?: string; onCommit: (v: number) => void }) {
  const shown = String(Number(value.toFixed(2)));
  const [text, setText] = useState(shown);
  useEffect(() => setText(shown), [shown]);
  const commit = () => {
    const v = parseFloat(text.replace(',', '.'));
    if (!Number.isFinite(v) || Math.abs(v - value) < 1e-9) return setText(shown);
    onCommit(v);
  };
  return (
    <Row label={label}>
      <div className="field">
        <input value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === 'Enter' && (e.target as HTMLInputElement).blur()} />
        {suffix && <span className="field-suffix">{suffix}</span>}
      </div>
    </Row>
  );
}

export function ReadOnly({ label, value }: { label: string; value: string }) {
  return (
    <div className="prop-row">
      <span className="prop-label">{label}</span>
      <span className="prop-value">{value}</span>
    </div>
  );
}

/** `advanced` sections are left out in beginner mode. */
export function Section({ title, children, advanced }: { title: string; children: ReactNode; advanced?: boolean }) {
  const beginner = useEditor((s) => s.mode === 'beginner');
  if (advanced && beginner) return null;
  return (
    <section className="panel-section">
      <h3>{title}</h3>
      {children}
    </section>
  );
}
