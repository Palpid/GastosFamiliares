import { useEffect, useState } from 'react';
import { recurringExpenses } from '../api/client';
import type { RecurringExpenseProposal, RecurringExpenseStatus } from '../api/types';
import EmptyState from '../components/EmptyState';

const STATUS_LABEL: Record<RecurringExpenseStatus, string> = {
  Active: 'Propuesta',
  PriceChanged: 'Cambio de precio',
  MissingExpected: 'Ha dejado de aparecer',
};

const STATUS_CLASS: Record<RecurringExpenseStatus, string> = {
  Active: 'badge-info',
  PriceChanged: 'badge-warn',
  MissingExpected: 'badge-danger',
};

const PERIODICITY_LABEL: Record<number, string> = {
  7: 'Semanal',
  30: 'Mensual',
  365: 'Anual',
};

const STATUS_DOT_COLOR: Record<RecurringExpenseStatus, string> = {
  Active: 'var(--info)',
  PriceChanged: 'var(--warn)',
  MissingExpected: 'var(--danger)',
};

// specs/059-reports-visual-overhaul (T05): tira de puntos por aparición (hasta las últimas 8,
// más reciente a la derecha y más opaca) — comunica el ritmo de la recurrencia de un vistazo,
// sin necesitar un gráfico de líneas para una serie tan corta.
function OccurrenceDots({ count, status }: { count: number; status: RecurringExpenseStatus }) {
  const shown = Math.min(count, 8);
  const color = STATUS_DOT_COLOR[status];
  return (
    <div style={{ display: 'flex', alignItems: 'center', gap: 4 }} title={`${count} apariciones`}>
      {Array.from({ length: shown }, (_, i) => (
        <span
          key={i}
          style={{
            width: i === shown - 1 ? 8 : 6,
            height: i === shown - 1 ? 8 : 6,
            borderRadius: '50%',
            background: color,
            opacity: 0.3 + (0.7 * (i + 1)) / shown,
            flexShrink: 0,
          }}
        />
      ))}
    </div>
  );
}

// specs/041-common-report-filters (US4, T018, FR-015/FR-016/FR-017): vista de solo lectura de
// propuestas de gasto recurrente — ninguna acción de esta vista escribe en ningún ticket, el
// estado de "propuesta" siempre se muestra distinguido de una clasificación confirmada.
export default function RecurringExpensesView() {
  const [proposals, setProposals] = useState<RecurringExpenseProposal[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setLoading(true);
    setError(null);
    recurringExpenses.list()
      .then(setProposals)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al cargar los gastos recurrentes'))
      .finally(() => setLoading(false));
  }, []);

  return (
    <div className="report-page">
      <div className="reports-landing-header">
        <h2 className="page-title">Gastos Recurrentes</h2>
        <p className="reports-landing-desc">
          Propuestas detectadas automáticamente a partir del historial — ninguna se aplica ni
          cambia la clasificación de ningún gasto hasta que tú lo confirmes.
        </p>
      </div>

      {loading && <div className="report-loading">Cargando propuestas...</div>}
      {error && <div className="report-error">Error: {error}</div>}
      {!loading && !error && proposals.length === 0 && (
        <EmptyState icon="refresh" title="No se ha detectado ningún gasto recurrente todavía." />
      )}

      {!loading && !error && proposals.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
          {proposals.map(p => {
            const last = p.occurrences[p.occurrences.length - 1];
            return (
              <div className="card" key={p.groupKey}>
                <div className="card-body" style={{ display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' }}>
                  <div style={{ flex: '1 1 200px' }}>
                    <div className="cell-strong" style={{ fontSize: 14 }}>{p.label}</div>
                    <span className="card-subtitle">
                      {PERIODICITY_LABEL[p.periodicityDays] ?? `${p.periodicityDays} días`} · {p.occurrences.length} apariciones
                    </span>
                  </div>

                  <OccurrenceDots count={p.occurrences.length} status={p.status} />

                  <div style={{ textAlign: 'right' }}>
                    <div className="stat-value" style={{ fontSize: 18 }}>
                      {last.amount.toFixed(2)} €{p.variableAmount ? <span className="card-subtitle"> (variable)</span> : null}
                    </div>
                    <span className="card-subtitle">última: {last.date}</span>
                  </div>

                  <span className={`badge ${STATUS_CLASS[p.status]}`}>{STATUS_LABEL[p.status]}</span>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
