import { useEffect, useState } from 'react';
import { genericArticles, priceIndex } from '../api/client';
import type { ArticlePriceEvolution, GenericArticleResponse } from '../api/types';
import { getCategoryColor } from '../utils/colors';
import { EvolutionChart } from '../components/EvolutionChart';
import EmptyState from '../components/EmptyState';

// specs/042-personal-price-index (US1, T007): evolución del precio unitario normalizado de un
// artículo genérico — no su importe de línea, que cambia con la cantidad comprada cada vez.
export default function PriceEvolutionReport() {
  const [articles, setArticles] = useState<GenericArticleResponse[]>([]);
  const [genericArticleId, setGenericArticleId] = useState<number | ''>('');
  const [evolution, setEvolution] = useState<ArticlePriceEvolution | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    genericArticles.getAll().then(setArticles).catch(() => {});
  }, []);

  useEffect(() => {
    if (genericArticleId === '') {
      setEvolution(null);
      return;
    }
    setLoading(true);
    setError(null);
    priceIndex.getEvolution(genericArticleId)
      .then(setEvolution)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al cargar la evolución de precio'))
      .finally(() => setLoading(false));
  }, [genericArticleId]);

  const chartPoints = (evolution?.points ?? []).map(p => ({
    label: p.date,
    value: p.unitPriceNormalized,
  }));
  const unitFamily = evolution?.points[0]?.unitFamily;

  return (
    <div className="report-page">
      <div className="reports-landing-header">
        <h2 className="page-title">Evolución de Precio</h2>
        <p className="reports-landing-desc">
          Precio por unidad normalizada (€/Kg, €/L, €/m o €/unidad) de un artículo a lo largo del
          tiempo — no el importe total pagado, que depende de cuánto se compró cada vez.
        </p>
      </div>

      <div className="report-filter-bar">
        <select
          value={genericArticleId}
          onChange={e => setGenericArticleId(e.target.value === '' ? '' : Number(e.target.value))}
          aria-label="Artículo genérico"
        >
          <option value="">Selecciona un artículo…</option>
          {articles.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}
        </select>
      </div>

      {genericArticleId === '' && (
        <EmptyState variant="compact" icon="filter" title="Selecciona un artículo para ver su evolución de precio." />
      )}
      {loading && <div className="report-loading">Cargando evolución...</div>}
      {error && <div className="report-error">Error: {error}</div>}

      {evolution && !loading && !error && (
        <>
          {evolution.points.length === 0 ? (
            <EmptyState
              variant="compact"
              icon="search"
              title={`Sin compras normalizables de este artículo en el histórico${evolution.excludedLinesCount > 0 ? ` (${evolution.excludedLinesCount} línea(s) sin comparación válida)` : ''}.`}
            />
          ) : (
            <>
              <div className="report-stat-row" style={{ display: 'flex', gap: 16, flexWrap: 'wrap', marginBottom: 16 }}>
                <div className="card" style={{ flex: '1 1 150px' }}>
                  <div className="card-body">
                    <span className="card-subtitle">Mínimo</span>
                    <div className="stat-value">{evolution.minPrice?.toFixed(2)} €/{unitFamily}</div>
                  </div>
                </div>
                <div className="card" style={{ flex: '1 1 150px' }}>
                  <div className="card-body">
                    <span className="card-subtitle">Media</span>
                    <div className="stat-value">{evolution.avgPrice?.toFixed(2)} €/{unitFamily}</div>
                  </div>
                </div>
                <div className="card" style={{ flex: '1 1 150px' }}>
                  <div className="card-body">
                    <span className="card-subtitle">Máximo</span>
                    <div className="stat-value">{evolution.maxPrice?.toFixed(2)} €/{unitFamily}</div>
                  </div>
                </div>
                <div className="card" style={{ flex: '1 1 150px' }}>
                  <div className="card-body">
                    <span className="card-subtitle">Último</span>
                    <div className="stat-value">{evolution.lastPrice?.toFixed(2)} €/{unitFamily}</div>
                  </div>
                </div>
              </div>

              {evolution.excludedLinesCount > 0 && (
                <div className="report-empty" style={{ marginBottom: 16 }}>
                  {evolution.excludedLinesCount} línea(s) de este artículo sin comparación válida (sin cantidad o unidad reconocida) — excluidas del cálculo.
                </div>
              )}

              <div className="card">
                <div className="card-body">
                  <EvolutionChart
                    data={chartPoints}
                    height={300}
                    color={getCategoryColor(11)}
                    formatValue={(v) => `${v.toFixed(2)} €/${unitFamily}`}
                  />
                </div>
              </div>

              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Fecha</th>
                      <th>Precio unitario</th>
                    </tr>
                  </thead>
                  <tbody>
                    {evolution.points.map((p, i) => (
                      <tr key={i}>
                        <td>{p.date}</td>
                        <td className="td-numeric cell-strong">{p.unitPriceNormalized.toFixed(2)} €/{p.unitFamily}</td>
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
