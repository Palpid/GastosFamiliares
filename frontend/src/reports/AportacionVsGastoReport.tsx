import { useEffect, useState } from 'react';
import ReportLayout from './ReportLayout';
import { CHART_COLORS, getMemberColor } from '../utils/colors';
import { members } from '../api/client';
import Avatar from '../components/Avatar';
import Icon from '../components/Icon';

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

// specs/059-reports-visual-overhaul (T03): comparación por miembro con el mismo lenguaje visual
// que MemberSplitWidget (Dashboard) — color por miembro, flecha semántica en el balance, dos
// barras (aportación/gasto) normalizadas al máximo del conjunto.
export default function AportacionVsGastoReport() {
  // reports.rs::aportacion_vs_gasto no expone memberId en tableData (solo el nombre) — se
  // resuelve contra el catálogo de miembros para reusar el mismo color que el resto de la app.
  const [memberIdByName, setMemberIdByName] = useState<Map<string, number>>(new Map());

  useEffect(() => {
    members.getAll()
      .then(list => setMemberIdByName(new Map(list.map(m => [m.name, m.id]))))
      .catch(() => {});
  }, []);

  return (
    <ReportLayout
      reportType="AportacionVsGasto"
      title="Aportación vs Gasto por Miembro"
      supportedFilters={[
        'movementType', 'payerMemberId', 'incomeRecipientMemberId', 'expenseBeneficiaryMemberId',
        'providerId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus',
      ]}
    >
      {({ tableData }) => {
        const rows = tableData.map(row => ({
          name: String(row['Miembro'] ?? row['name'] ?? ''),
          aportacion: Number(row['Aportación'] ?? 0),
          gasto: Number(row['Gasto'] ?? 0),
          balance: Number(row['Balance'] ?? 0),
        }));
        const maxVal = Math.max(...rows.flatMap(r => [r.aportacion, r.gasto]), 1);

        return (
          <div className="card">
            <div className="card-body">
              <div style={{ display: 'flex', flexDirection: 'column', gap: 18 }}>
                {rows.map((member, i) => {
                  const memberId = memberIdByName.get(member.name);
                  const color = memberId !== undefined ? getMemberColor(memberId) : CHART_COLORS[i % CHART_COLORS.length];
                  const contribPct = (member.aportacion / maxVal) * 100;
                  const expensePct = (member.gasto / maxVal) * 100;
                  const isPositive = member.balance >= 0;

                  return (
                    <div key={member.name}>
                      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 8 }}>
                        <Avatar name={member.name} color={color} size="sm" />
                        <span style={{ fontSize: 13, fontWeight: 500, color: 'var(--ink-1)' }}>
                          {member.name}
                        </span>
                        <span
                          className="tabular"
                          style={{
                            marginLeft: 'auto',
                            display: 'inline-flex',
                            alignItems: 'center',
                            gap: 3,
                            fontSize: 12,
                            fontWeight: 600,
                            color: isPositive ? 'var(--ok)' : 'var(--danger)',
                          }}
                        >
                          <Icon name={isPositive ? 'arrowUp' : 'arrowDown'} size={11} />
                          {isPositive ? '+' : ''}{formatCurrency(member.balance)}
                        </span>
                      </div>

                      <div style={{ display: 'flex', flexDirection: 'column', gap: 4, paddingLeft: 30 }}>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <span style={{ fontSize: 10, color: 'var(--ink-3)', width: 56, flexShrink: 0 }}>Aport.</span>
                          <div className="bar-track" style={{ flex: 1 }}>
                            <div className="bar-fill" style={{ width: `${contribPct}%`, background: 'var(--ok)' }} />
                          </div>
                          <span className="tabular" style={{ fontSize: 11, color: 'var(--ink-3)', minWidth: 72, textAlign: 'right' }}>
                            {formatCurrency(member.aportacion)}
                          </span>
                        </div>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                          <span style={{ fontSize: 10, color: 'var(--ink-3)', width: 56, flexShrink: 0 }}>Gasto</span>
                          <div className="bar-track" style={{ flex: 1 }}>
                            <div className="bar-fill" style={{ width: `${expensePct}%`, background: 'var(--danger)' }} />
                          </div>
                          <span className="tabular" style={{ fontSize: 11, color: 'var(--ink-3)', minWidth: 72, textAlign: 'right' }}>
                            {formatCurrency(member.gasto)}
                          </span>
                        </div>
                      </div>
                    </div>
                  );
                })}
              </div>
            </div>
          </div>
        );
      }}
    </ReportLayout>
  );
}
