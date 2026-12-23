import { useEffect, useState } from 'react';
import { priceIndex } from '../api/client';
import type { PriceIndexSettings, PersonalPriceIndex } from '../api/types';
import EmptyState from '../components/EmptyState';

function todayIso(): string {
  const now = new Date();
  return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
}

// specs/042-personal-price-index (US3, T017): IPC personal — índice Laspeyres con periodo base
// fijo, siempre indicado explícitamente (FR-007a), y sustituciones señaladas sin continuidad
// silenciosa (FR-015).
export default function PersonalIpcReport() {
  const [settings, setSettingsState] = useState<PriceIndexSettings | null>(null);
  const [baseFrom, setBaseFrom] = useState('');
  const [baseTo, setBaseTo] = useState('');
  const [toDate, setToDate] = useState(todayIso());
  const [ipc, setIpc] = useState<PersonalPriceIndex | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    priceIndex.getSettings().then(s => {
      setSettingsState(s);
      if (s.baseFromDate) setBaseFrom(s.baseFromDate);
      if (s.baseToDate) setBaseTo(s.baseToDate);
    }).catch(() => {});
  }, []);

  useEffect(() => {
    if (!settings?.baseFromDate || !settings?.baseToDate) {
      setLoading(false);
      return;
    }
    setLoading(true);
    setError(null);
    priceIndex.getIpc(toDate)
      .then(setIpc)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al calcular el índice'))
      .finally(() => setLoading(false));
  }, [settings, toDate]);

  const handleSaveSettings = () => {
    if (!baseFrom || !baseTo) return;
    priceIndex.setSettings({ baseFromDate: baseFrom, baseToDate: baseTo })
      .then(setSettingsState)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al guardar el periodo base'));
  };

  const configured = !!(settings?.baseFromDate && settings?.baseToDate);

  return (
    <div className="report-page">
      <div className="reports-landing-header">
        <h2 className="page-title">IPC Personal</h2>
        <p className="reports-landing-desc">
          Índice ponderado (tipo Laspeyres) de la cesta que tu familia realmente compra, comparado
          siempre contra un periodo base fijo.
        </p>
      </div>

      <div className="card" style={{ marginBottom: 16 }}>
        <div className="card-body">
          <span className="card-subtitle">Periodo base {configured ? '(ya configurado)' : '(sin configurar)'}</span>
          <div style={{ display: 'flex', gap: 8, alignItems: 'center', marginTop: 8, flexWrap: 'wrap' }}>
            <label>Desde <input type="date" value={baseFrom} onChange={e => setBaseFrom(e.target.value)} /></label>
            <label>Hasta <input type="date" value={baseTo} onChange={e => setBaseTo(e.target.value)} /></label>
            <button className="btn btn-sm btn-secondary" onClick={handleSaveSettings}>Guardar periodo base</button>
          </div>
        </div>
      </div>

      {!configured && (
        <EmptyState variant="compact" icon="filter" title="Configura el periodo base para poder calcular el índice." />
      )}

      {configured && (
        <>
          <div className="report-filter-bar">
            <label>Consultar hasta <input type="date" value={toDate} onChange={e => setToDate(e.target.value)} /></label>
          </div>

          {loading && <div className="report-loading">Calculando índice...</div>}
          {error && <div className="report-error">Error: {error}</div>}

          {ipc && !loading && !error && (
            <>
              <div className="card" style={{ marginBottom: 16 }}>
                <div className="card-body">
                  <span className="card-subtitle">
                    Índice — base {ipc.baseFromDate} a {ipc.baseToDate}, periodo {ipc.periodFrom} a {ipc.periodTo}
                  </span>
                  <div
                    className="stat-value stat-value--lg"
                    style={{ color: ipc.indexValue > 100 ? 'var(--danger)' : ipc.indexValue < 100 ? 'var(--ok)' : undefined }}
                  >
                    {ipc.indexValue.toFixed(1)}
                  </div>
                  <span className="card-subtitle">(100 = igual que el periodo base)</span>
                </div>
              </div>

              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Artículo</th>
                      <th>Peso en la cesta base</th>
                      <th>Contribución al cambio</th>
                      <th>Sustitución</th>
                    </tr>
                  </thead>
                  <tbody>
                    {ipc.contributors.map(c => (
                      <tr key={c.genericArticleId}>
                        <td>{c.label}</td>
                        <td className="td-numeric">{c.baseWeight.toFixed(1)}%</td>
                        <td className="td-numeric" style={{ color: c.contributionToChange >= 0 ? 'var(--danger)' : 'var(--ok)' }}>
                          {c.contributionToChange >= 0 ? '+' : ''}{c.contributionToChange.toFixed(2)} €
                        </td>
                        <td>
                          {c.substitution
                            ? `sustituido desde ${c.substitution.effectiveDate}`
                            : '—'}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </>
          )}
        </>
      )}
    </div>
  );
}
