/**
 * HeaderField — display/edit toggle field with label, value, and modes.
 * Supports icon prefix, mono, numeric, strong, and avatar display modes.
 * Uses .label and .input CSS classes from styles.css. In edit mode the
 * input also gets .field-editing, which gives it a background/border
 * distinct from the .card that contains it (T01 — .input alone shares
 * --bg-elev with .card, so it was visually indistinguishable from it).
 */

import type { ChangeEvent } from 'react';
import Icon from './Icon';
import Avatar from './Avatar';

interface HeaderFieldProps {
  label: string;
  value: string;
  editing?: boolean;
  icon?: string;
  mono?: boolean;
  numeric?: boolean;
  strong?: boolean;
  avatar?: { name: string; color: string };
  valueColor?: string;
  onChange?: (value: string) => void;
}

export default function HeaderField({
  label,
  value,
  editing = false,
  icon,
  mono = false,
  numeric = false,
  strong = false,
  avatar,
  valueColor,
  onChange,
}: HeaderFieldProps) {
  const handleChange = (e: ChangeEvent<HTMLInputElement>) => {
    onChange?.(e.target.value);
  };

  return (
    <div>
      <div className="label" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
        {icon && <Icon name={icon} size={11} />}
        {label}
      </div>
      {editing ? (
        <input className="input field-editing" defaultValue={value} onChange={handleChange} />
      ) : (
        <div
          style={{
            fontSize: strong ? 16 : 13,
            fontFamily: mono ? 'var(--font-mono)' : strong ? 'var(--font-display)' : 'inherit',
            fontWeight: strong ? 600 : 500,
            textAlign: numeric ? 'right' : 'left',
            display: 'flex',
            alignItems: 'center',
            gap: 6,
            fontVariantNumeric: numeric ? 'tabular-nums' : 'normal',
            color: valueColor,
          }}
        >
          {avatar && <Avatar name={avatar.name} color={avatar.color} size="sm" />}
          {value || '—'}
        </div>
      )}
    </div>
  );
}
