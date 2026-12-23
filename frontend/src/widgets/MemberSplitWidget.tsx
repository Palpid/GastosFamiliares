import Avatar from '../components/Avatar';
import { getMemberColor } from '../utils/colors';
import type { MemberSplitItem } from '../api/types';
import Icon from '../components/Icon';

interface MemberSplitWidgetProps {
  data: MemberSplitItem[];
  loading?: boolean;
  error?: string | null;
}

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

export default function MemberSplitWidget({ data, loading, error }: MemberSplitWidgetProps) {
  const empty = !data || data.length === 0;

  // Calculate max value for bar normalization
  const maxVal = Math.max(
    ...(data ?? []).flatMap(d => [d.expense, d.contribution]),
    1,
  );

  return (
    <div className="widget">
      <div className="widget-header">
        <h2 className="widget-title">Aportación vs Gasto</h2>
      </div>
      <div className="widget-body">
        {loading && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16, padding: '12px 0' }}>
            {[1, 2, 3, 4].map(i => (
              <div key={i} style={{ display: 'flex', gap: 10, alignItems: 'center' }}>
                <div style={{ width: 28, height: 28, borderRadius: '50%', background: 'var(--bg-sunken)', animation: 'pulse 1.5s ease-in-out infinite' }} />
                <div style={{ flex: 1, display: 'flex', flexDirection: 'column', gap: 6 }}>
                  <div style={{ height: 6, borderRadius: 100, background: 'var(--bg-sunken)', animation: 'pulse 1.5s ease-in-out infinite' }} />
                  <div style={{ height: 6, borderRadius: 100, background: 'var(--bg-sunken)', animation: 'pulse 1.5s ease-in-out infinite', width: '60%' }} />
                </div>
              </div>
            ))}
          </div>
        )}
        {!loading && error && (
          <div style={{ color: 'var(--danger)', fontSize: 13, textAlign: 'center', padding: 24 }}>
            {error}
          </div>
        )}
        {!loading && !error && empty && (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 8, color: 'var(--ink-3)', fontSize: 13, textAlign: 'center', padding: 24 }}>
            <Icon name="users" size={16} />
            Sin datos de miembros
          </div>
        )}
        {!loading && !error && !empty && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 14, padding: '4px 0' }}>
            {(data ?? []).map(member => {
              const memberColor = getMemberColor(member.memberId);
              const expensePct = (member.expense / maxVal) * 100;
              const contribPct = (member.contribution / maxVal) * 100;
              const balance = member.balance;
              const isPositive = balance >= 0;

              return (
                <div key={member.memberId}>
                  {/* Member header row */}
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
                    <Avatar name={member.memberName} color={memberColor} size="sm" />
                    <span style={{ fontSize: 13, fontWeight: 500, color: 'var(--ink-1)' }}>
                      {member.memberName}
                    </span>
                    <span
                      style={{
                        marginLeft: 'auto',
                        display: 'inline-flex',
                        alignItems: 'center',
                        gap: 3,
                        fontSize: 12,
                        fontWeight: 600,
                        fontVariantNumeric: 'tabular-nums',
                        color: isPositive ? 'var(--ok)' : 'var(--danger)',
                      }}
                    >
                      <Icon name={isPositive ? 'arrowUp' : 'arrowDown'} size={11} />
                      {isPositive ? '+' : ''}{formatCurrency(balance)}
                    </span>
                  </div>

                  {/* Bars */}
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4, paddingLeft: 30 }}>
                    {/* Expense bar */}
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      <span style={{ fontSize: 10, color: 'var(--ink-3)', width: 52, flexShrink: 0 }}>Gasto</span>
                      <div className="bar-track" style={{ flex: 1 }}>
                        <div
                          className="bar-fill"
                          style={{ width: `${expensePct}%`, background: 'var(--danger)' }}
                        />
                      </div>
                      <span style={{
                        fontSize: 11,
                        color: 'var(--ink-3)',
                        fontVariantNumeric: 'tabular-nums',
                        minWidth: 60,
                        textAlign: 'right',
                      }}>
                        {formatCurrency(member.expense)}
                      </span>
                    </div>

                    {/* Contribution bar */}
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                      <span style={{ fontSize: 10, color: 'var(--ink-3)', width: 52, flexShrink: 0 }}>Aport.</span>
                      <div className="bar-track" style={{ flex: 1 }}>
                        <div
                          className="bar-fill"
                          style={{ width: `${contribPct}%`, background: 'var(--ok)' }}
                        />
                      </div>
                      <span style={{
                        fontSize: 11,
                        color: 'var(--ink-3)',
                        fontVariantNumeric: 'tabular-nums',
                        minWidth: 60,
                        textAlign: 'right',
                      }}>
                        {formatCurrency(member.contribution)}
                      </span>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
