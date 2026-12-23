/**
 * SplitBlock — side-by-side split component for the ticket detail page.
 * Shows member rows with Avatar, name, percentage/amount input,
 * add-member chips, and sum validation.
 *
 * When a member is added or removed, a popover asks whether to
 * redistribute evenly. "Sí" calls redistributeEqual; "No" keeps
 * current percentages (new member at 0%).
 */

import { useState, useRef, useCallback, type ChangeEvent } from 'react';
import * as Popover from '@radix-ui/react-popover';
import { redistributeEqual } from '../utils/splits';
import Icon from './Icon';
import Avatar from './Avatar';

export interface SplitRow {
  memberId: number;
  pct: number;
  amount: number;
}

export interface SplitMember {
  id: number;
  name: string;
  color: string;
}

interface SplitBlockProps {
  title: string;
  subtitle: string;
  icon: string;
  color: string;
  rows: SplitRow[];
  setRows: (rows: SplitRow[]) => void;
  total: number;
  mode: 'pct' | 'eur';
  sumPct: number;
  /** All members available for adding (typically adults+children) */
  availableMembers: SplitMember[];
}

export default function SplitBlock({
  title,
  subtitle,
  icon,
  color,
  rows,
  setRows,
  total,
  mode,
  sumPct,
  availableMembers,
}: SplitBlockProps) {
  const valid = Math.abs(sumPct - 100) < 0.01;

  // Popover state for "¿Repartir por igual?" prompt
  const [popoverOpen, setPopoverOpen] = useState(false);
  // Ref holds the pending rows so the popover callback reads the latest value
  // after the state update that triggered it.
  const pendingRowsRef = useRef<SplitRow[]>(rows);

  /** Open the redistribution popover with the given rows snapshot. */
  const askRedistribute = useCallback((nextRows: SplitRow[]) => {
    pendingRowsRef.current = nextRows;
    // Defer opening so the parent state update has been flushed
    // (React 19 batches state updates in event handlers).
    setPopoverOpen(true);
  }, []);

  const handleYes = useCallback(() => {
    setRows(redistributeEqual(pendingRowsRef.current, total));
    setPopoverOpen(false);
  }, [setRows, total]);

  const handleNo = useCallback(() => {
    setPopoverOpen(false);
  }, []);

  const addMember = (memberId: number) => {
    if (rows.find((r) => r.memberId === memberId)) return;
    const next = [...rows, { memberId, pct: 0, amount: 0 }];
    setRows(next);
    askRedistribute(next);
  };

  const removeRow = (memberId: number) => {
    const next = rows.filter((r) => r.memberId !== memberId);
    setRows(next);
    askRedistribute(next);
  };

  const updateRow = (memberId: number, key: 'pct' | 'amount', val: number) => {
    setRows(
      rows.map((r) => {
        if (r.memberId !== memberId) return r;
        const updated = { ...r, [key]: val };
        if (key === 'pct' && total > 0) {
          updated.amount = (val / 100) * total;
        }
        if (key === 'amount' && total > 0) {
          updated.pct = total !== 0 ? (val / total) * 100 : 0;
        }
        return updated;
      }),
    );
  };

  const toAdd = availableMembers.filter((m) => !rows.find((r) => r.memberId === m.id));
  const totalAmount = rows.reduce((a, r) => a + r.amount, 0);

  const handleInputChange =
    (memberId: number, key: 'pct' | 'amount') =>
    (e: ChangeEvent<HTMLInputElement>) => {
      updateRow(memberId, key, parseFloat(e.target.value) || 0);
    };

  return (
    <Popover.Root open={popoverOpen} onOpenChange={setPopoverOpen}>
    <div style={{ background: 'var(--bg-sunken)', borderRadius: 'var(--r-md)', padding: 14 }}>
      {/* Title */}
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 4 }}>
        <Icon name={icon} size={15} style={{ color }} />
        <span style={{ fontWeight: 600, fontSize: 14 }}>{title}</span>
      </div>
      <div style={{ fontSize: 12, color: 'var(--ink-3)', marginBottom: 12 }}>{subtitle}</div>

      {/* Member rows */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
        {rows.map((r) => {
          const m = availableMembers.find((m) => m.id === r.memberId);
          const name = m?.name ?? `Miembro ${r.memberId}`;
          const memberColor = m?.color ?? 'var(--ink-4)';

          return (
            <div
              key={r.memberId}
              style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0' }}
            >
              <Avatar name={name} color={memberColor} size="sm" />
              <span style={{ flex: 1, fontWeight: 500, fontSize: 13 }}>{name}</span>
              {mode === 'pct' ? (
                <>
                  <input
                    className="input"
                    style={{ width: 70, height: 30, textAlign: 'right' }}
                    value={r.pct.toFixed(0)}
                    onChange={handleInputChange(r.memberId, 'pct')}
                  />
                  <span style={{ width: 14, fontSize: 12, color: 'var(--ink-3)' }}>%</span>
                  <span
                    style={{
                      width: 60,
                      textAlign: 'right',
                      fontVariantNumeric: 'tabular-nums',
                      fontSize: 12,
                      color: 'var(--ink-3)',
                    }}
                  >
                    {totalAmount > 0 ? r.amount.toFixed(2) + '€' : ''}
                  </span>
                </>
              ) : (
                <>
                  <input
                    className="input"
                    style={{ width: 90, height: 30, textAlign: 'right' }}
                    value={r.amount.toFixed(2)}
                    onChange={handleInputChange(r.memberId, 'amount')}
                  />
                  <span style={{ width: 14, fontSize: 12, color: 'var(--ink-3)' }}>€</span>
                  <span
                    style={{
                      width: 60,
                      textAlign: 'right',
                      fontVariantNumeric: 'tabular-nums',
                      fontSize: 12,
                      color: 'var(--ink-3)',
                    }}
                  >
                    {r.pct.toFixed(0)}%
                  </span>
                </>
              )}
              {rows.length > 1 && (
                <Popover.Anchor asChild>
                  <button
                    className="btn btn-ghost btn-icon btn-sm"
                    onClick={() => removeRow(r.memberId)}
                    aria-label="Quitar miembro del reparto"
                    title="Quitar miembro del reparto"
                  >
                    <Icon name="x" size={12} />
                  </button>
                </Popover.Anchor>
              )}
            </div>
          );
        })}
      </div>

      {/* Add member chips */}
      {toAdd.length > 0 && (
        <div
          style={{
            marginTop: 10,
            paddingTop: 10,
            borderTop: '1px dashed var(--line-strong)',
          }}
        >
          <div style={{ fontSize: 12, color: 'var(--ink-3)', marginBottom: 6 }}>Añadir miembro</div>
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
            {toAdd.map((m) => (
              <Popover.Anchor asChild key={m.id}>
                <button
                  className="chip"
                  style={{ cursor: 'pointer' }}
                  onClick={() => addMember(m.id)}
                >
                  <Avatar name={m.name} color={m.color} size="sm" /> + {m.name}
                </button>
              </Popover.Anchor>
            ))}
          </div>
        </div>
      )}

      {/* Sum validation */}
      <div
        style={{
          marginTop: 12,
          paddingTop: 10,
          borderTop: '1px solid var(--line)',
          display: 'flex',
          justifyContent: 'space-between',
          alignItems: 'center',
        }}
      >
        <span
          style={{
            fontWeight: 600,
            fontSize: 14,
            color: valid ? 'var(--ok)' : 'var(--danger)',
          }}
        >
          Total {sumPct.toFixed(0)}%
        </span>
        <span style={{ fontVariantNumeric: 'tabular-nums', fontWeight: 600 }}>
          {totalAmount.toFixed(2)}€
        </span>
      </div>
      {!valid && (
        <div style={{ fontSize: 12, color: 'var(--danger)', marginTop: 4 }}>
          El reparto no cuadra (debe sumar 100%)
        </div>
      )}

      {/* Redistribution popover */}
      <Popover.Portal>
        <Popover.Content className="popover-content" side="bottom" align="center" sideOffset={8}>
          <div style={{ fontSize: 13, fontWeight: 500, marginBottom: 10 }}>
            ¿Repartir por igual?
          </div>
          <div style={{ display: 'flex', gap: 8, justifyContent: 'flex-end' }}>
            <button className="btn btn-ghost" onClick={handleNo}>
              No
            </button>
            <button className="btn" onClick={handleYes}>
              Sí
            </button>
          </div>
          <Popover.Arrow className="popover-arrow" />
        </Popover.Content>
      </Popover.Portal>
    </div>
    </Popover.Root>
  );
}
