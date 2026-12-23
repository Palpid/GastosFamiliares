import { useEffect, useState } from 'react';
import { BarChart, Bar, Cell, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer } from 'recharts';
import { genericArticles, priceIndex } from '../api/client';
import type { EstablishmentPriceComparison, GenericArticleResponse } from '../api/types';
import { CHART_COLORS } from '../utils/colors';
import EmptyState from '../components/EmptyState';

// specs/042-personal-price-index (US4, T021): precio unitario normalizado del mismo artículo
// comparado entre establecimientos — comparación real, no el importe de línea sin normalizar.
export default function EstablishmentPriceComparisonReport() {
  const [articles, setArticles] = useState<GenericArticleResponse[]>([]);
  const [genericArticleId, setGenericArticleId] = useState<number | ''>('');
  const [comparison, setComparison] = useState<EstablishmentPriceComparison | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    genericArticles.getAll().then(setArticles).catch(() => {});
  }, []);

  useEffect(() => {
    if (genericArticleId === '') {
      setComparison(null);
      return;
    }
    setLoading(true);
    setError(null);
    priceIndex.compareEstablishments(genericArticleId)
      .then(setComparison)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al comparar precios'))
      .finally(() => setLoading(false));
  }, [genericArticleId]);

  const unitFamily = comparison?.establishments[0]?.unitFamily;
  const chartRows = (comparison?.establishments ?? []).map(e => ({ name: e.label, value: e.unitPriceNormalized }));
  // specs/059-reports-visual-overhaul (T03): barra proporcional al máximo precio del conjunto
  // actual, mismo criterio que T02 — color por establecimiento, coherente entre gráfico y tabla.
  const maxPrecio = (comparison?.establishments ?? []).reduce((max, e) => Math.max(max, e.unitPriceNormalized), 0);

  return (
    <div className="report-page">
      <div className="reports-landing-header">
        <h2 className="page-title">Comparación de Precio</h2>
        <p className="reports-landing-desc">
          Precio unitario normalizado del mismo artículo entre establecimientos — comparable de
          verdad aunque cambie el tamaño de la presentación.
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
        <EmptyState variant="compact" icon="filter" title="Selecciona un artículo para comparar su precio entre establecimientos." />
      )}
      {loading && <div className="report-loading">Comparando...</div>}
      {error && <div className="report-error">Error: {error}</div>}

      {comparison && !loading && !error && (
        comparison.establishments.length === 0 ? (
          <EmptyState
            variant="compact"
            icon="search"
            title={`Sin compras normalizables de este artículo${comparison.excludedLinesCount > 0 ? ` (${comparison.excludedLinesCount} línea(s) sin comparación válida)` : ''}.`}
          />
        ) : (
          <>
            <div className="card">
              <div className="card-body">
                <ResponsiveContainer width="100%" height={Math.max(250, chartRows.length * 50)}>
                  <BarChart data={chartRows} layout="vertical" margin={{ top: 20, right: 30, left: 100, bottom: 5 }}>
                    <CartesianGrid strokeDasharray="3 3" />
                    <XAxis type="number" />
                    <YAxis dataKey="name" type="category" width={120} tick={{ fontSize: 12 }} />
                    <Tooltip formatter={(value) => `${Number(value).toFixed(2)} €/${unitFamily}`} />
                    <Bar dataKey="value" radius={[0, 4, 4, 0]} name={`€/${unitFamily}`}>
                      {chartRows.map((_, i) => (
                        <Cell key={i} fill={CHART_COLORS[i % CHART_COLORS.length]} />
                      ))}
                    </Bar>
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Establecimiento</th>
                    <th>Precio unitario</th>
                    <th>Compras</th>
                  </tr>
                </thead>
                <tbody>
                  {comparison.establishments.map((e, i) => {
                    const pct = maxPrecio > 0 ? (e.unitPriceNormalized / maxPrecio) * 100 : 0;
                    const color = CHART_COLORS[i % CHART_COLORS.length];
                    return (
                      <tr key={i}>
                        <td>
                          <div className="cell-strong">{e.label}</div>
                          <div className="bar-track" style={{ marginTop: 4 }}>
                            <div className="bar-fill" style={{ width: `${pct}%`, background: color }} />
                          </div>
                        </td>
                        <td className="td-numeric cell-strong">{e.unitPriceNormalized.toFixed(2)} €/{e.unitFamily}</td>
                        <td className="td-numeric">{e.occurrences}</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </>
        )
      )}
    </div>
  );
}
