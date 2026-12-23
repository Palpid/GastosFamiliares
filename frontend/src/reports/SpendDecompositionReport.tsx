import { useEffect, useState } from 'react';
import { categories, genericArticles, priceIndex, isCategorySpendDecomposition } from '../api/client';
import type {
  ArticleSpendDecomposition,
  CategorySpendDecomposition,
  CategoryResponse,
  GenericArticleResponse,
} from '../api/types';
import EmptyState from '../components/EmptyState';
import Icon from '../components/Icon';

type Target = { kind: 'article'; id: number } | { kind: 'category'; id: number } | null;

function defaultPeriod(monthsAgo: number): { from: string; to: string } {
  const now = new Date();
  const d = new Date(now.getFullYear(), now.getMonth() - monthsAgo, 1);
  const from = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-01`;
  const lastDay = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
  const to = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`;
  return { from, to };
}

function formatSigned(value: number): string {
  return `${value >= 0 ? '+' : ''}${value.toFixed(2)} €`;
}

type BridgeEffect = { label: string; value: number; color: string };
type BridgeStep = { label: string; from: number; to: number; color: string; valueLabel: string; strong?: boolean };

function buildBridgeSteps(spend1: number, spend2: number, effects: BridgeEffect[]): BridgeStep[] {
  // Los dos extremos (totales reales) van en tono neutro-fuerte (`--ink-2`) a propósito distinto
  // de los efectos semánticos (info/danger/ok) — para que un "Efecto precio" al alza en rojo no
  // se confunda visualmente con la barra de "Gasto periodo 2".
  const steps: BridgeStep[] = [
    { label: 'Gasto periodo 1', from: 0, to: spend1, color: 'var(--ink-2)', valueLabel: `${spend1.toFixed(2)} €`, strong: true },
  ];
  let cursor = spend1;
  for (const effect of effects) {
    const next = cursor + effect.value;
    steps.push({ label: effect.label, from: cursor, to: next, color: effect.color, valueLabel: formatSigned(effect.value) });
    cursor = next;
  }
  steps.push({ label: 'Gasto periodo 2', from: 0, to: spend2, color: 'var(--ink-2)', valueLabel: `${spend2.toFixed(2)} €`, strong: true });
  return steps;
}

// specs/059-reports-visual-overhaul (T05): puente/waterfall — cada barra flotante es un efecto
// (cantidad/precio/hábitos) que arranca donde acabó la anterior, para ver de un vistazo cuánto
// "empuja" cada causa el gasto de periodo 1 a periodo 2, en vez de 4-5 cards sueltas sin relación
// visual entre ellas.
function SpendBridge({ spend1, spend2, effects }: { spend1: number; spend2: number; effects: BridgeEffect[] }) {
  const steps = buildBridgeSteps(spend1, spend2, effects);
  const max = Math.max(1, ...steps.map(s => Math.max(Math.abs(s.from), Math.abs(s.to))));

  return (
    <div className="card" style={{ marginBottom: 16 }}>
      <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
        {steps.map(s => {
          const lo = Math.min(s.from, s.to);
          const hi = Math.max(s.from, s.to);
          return (
            <div key={s.label} style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <span style={{ fontSize: 12, color: 'var(--ink-3)', width: 140, flexShrink: 0 }}>{s.label}</span>
              <div className="bar-track" style={{ flex: 1, height: 14, position: 'relative' }}>
                <div
                  className="bar-fill"
                  style={{
                    position: 'absolute',
                    height: '100%',
                    left: `${(lo / max) * 100}%`,
                    width: `${Math.max(((hi - lo) / max) * 100, 0.6)}%`,
                    background: s.color,
                  }}
                />
              </div>
              <span
                className={`tabular td-numeric${s.strong ? ' cell-strong' : ''}`}
                style={{ minWidth: 90, textAlign: 'right', fontSize: 12 }}
              >
                {s.valueLabel}
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

// specs/042-personal-price-index (US2, T012): distingue "he gastado más" (cambio de hábitos/
// cantidad) de "ha subido el precio" — nunca presenta comprar más al mismo precio como inflación.
export default function SpendDecompositionReport() {
  const [articles, setArticles] = useState<GenericArticleResponse[]>([]);
  const [categoryList, setCategoryList] = useState<CategoryResponse[]>([]);
  const [target, setTarget] = useState<Target>(null);
  const period1Default = defaultPeriod(1);
  const period2Default = defaultPeriod(0);
  const [period1From, setPeriod1From] = useState(period1Default.from);
  const [period1To, setPeriod1To] = useState(period1Default.to);
  const [period2From, setPeriod2From] = useState(period2Default.from);
  const [period2To, setPeriod2To] = useState(period2Default.to);
  const [result, setResult] = useState<ArticleSpendDecomposition | CategorySpendDecomposition | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    genericArticles.getAll().then(setArticles).catch(() => {});
    categories.getAll().then(setCategoryList).catch(() => {});
  }, []);

  useEffect(() => {
    if (!target) {
      setResult(null);
      return;
    }
    setLoading(true);
    setError(null);
    priceIndex.getSpendDecomposition({
      genericArticleId: target.kind === 'article' ? target.id : undefined,
      categoryId: target.kind === 'category' ? target.id : undefined,
      period1From, period1To, period2From, period2To,
    })
      .then(setResult)
      .catch(err => setError(err instanceof Error ? err.message : 'Error al calcular la descomposición'))
      .finally(() => setLoading(false));
  }, [target, period1From, period1To, period2From, period2To]);

  return (
    <div className="report-page">
      <div className="reports-landing-header">
        <h2 className="page-title">Gasto vs Precio</h2>
        <p className="reports-landing-desc">
          Distingue si el gasto cambió porque compraste más/menos cantidad, o porque el precio
          unitario subió o bajó de verdad.
        </p>
      </div>

      <div className="report-filter-bar" style={{ flexWrap: 'wrap', gap: 8 }}>
        <select
          value={target?.kind === 'article' ? target.id : ''}
          onChange={e => setTarget(e.target.value ? { kind: 'article', id: Number(e.target.value) } : null)}
          aria-label="Artículo genérico"
        >
          <option value="">Artículo…</option>
          {articles.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}
        </select>
        <select
          value={target?.kind === 'category' ? target.id : ''}
          onChange={e => setTarget(e.target.value ? { kind: 'category', id: Number(e.target.value) } : null)}
          aria-label="Categoría"
        >
          <option value="">…o categoría</option>
          {categoryList.map(c => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
        <label>Periodo 1: <input type="date" value={period1From} onChange={e => setPeriod1From(e.target.value)} /> a <input type="date" value={period1To} onChange={e => setPeriod1To(e.target.value)} /></label>
        <label>Periodo 2: <input type="date" value={period2From} onChange={e => setPeriod2From(e.target.value)} /> a <input type="date" value={period2To} onChange={e => setPeriod2To(e.target.value)} /></label>
      </div>

      {!target && <EmptyState variant="compact" icon="filter" title="Selecciona un artículo o una categoría para comparar dos periodos." />}
      {loading && <div className="report-loading">Calculando...</div>}
      {error && <div className="report-error">Error: {error}</div>}

      {result && !loading && !error && (
        <>
          <div className="card" style={{ marginBottom: 16 }}>
            <div className="card-body" style={{ display: 'flex', alignItems: 'center', gap: 20, flexWrap: 'wrap' }}>
              <div>
                <span className="card-subtitle">Gasto periodo 1</span>
                <div className="stat-value">{result.spendPeriod1.toFixed(2)} €</div>
              </div>
              <Icon
                name={result.spendPeriod2 >= result.spendPeriod1 ? 'arrowUp' : 'arrowDown'}
                size={16}
                style={{ color: 'var(--ink-3)' }}
              />
              <div>
                <span className="card-subtitle">Gasto periodo 2</span>
                <div className="stat-value">{result.spendPeriod2.toFixed(2)} €</div>
              </div>
              <span className="badge badge-neutral" style={{ marginLeft: 'auto' }}>
                {formatSigned(result.spendPeriod2 - result.spendPeriod1)}
              </span>
            </div>
          </div>

          {!isCategorySpendDecomposition(result) && result.habitsOnly && (
            <div className="report-empty">
              Este artículo solo tiene datos comparables en uno de los dos periodos — el cambio de
              gasto no se puede repartir entre precio y cantidad.
            </div>
          )}

          {!isCategorySpendDecomposition(result) && !result.habitsOnly && (
            <SpendBridge
              spend1={result.spendPeriod1}
              spend2={result.spendPeriod2}
              effects={[
                { label: 'Efecto cantidad', value: result.quantityEffect, color: 'var(--info)' },
                { label: 'Efecto precio', value: result.priceEffect, color: result.priceEffect >= 0 ? 'var(--danger)' : 'var(--ok)' },
              ]}
            />
          )}

          {isCategorySpendDecomposition(result) && (
            <>
              <SpendBridge
                spend1={result.spendPeriod1}
                spend2={result.spendPeriod2}
                effects={[
                  { label: 'Efecto cantidad', value: result.quantityEffect, color: 'var(--info)' },
                  { label: 'Efecto precio', value: result.priceEffect, color: result.priceEffect >= 0 ? 'var(--danger)' : 'var(--ok)' },
                  { label: 'Cambio de hábitos', value: result.habitsEffect, color: 'var(--neutral)' },
                ]}
              />
              <div className="table-wrap">
                <table className="table">
                  <thead>
                    <tr>
                      <th>Artículo</th>
                      <th>Gasto P1</th>
                      <th>Gasto P2</th>
                      <th>Efecto precio</th>
                      <th>Efecto cantidad</th>
                    </tr>
                  </thead>
                  <tbody>
                    {result.articles.map(a => (
                      <tr key={a.genericArticleId}>
                        <td>{articles.find(x => x.id === a.genericArticleId)?.name ?? a.genericArticleId}</td>
                        <td className="td-numeric">{a.spendPeriod1.toFixed(2)} €</td>
                        <td className="td-numeric">{a.spendPeriod2.toFixed(2)} €</td>
                        <td className="td-numeric" style={{ color: a.habitsOnly ? undefined : (a.priceEffect >= 0 ? 'var(--danger)' : 'var(--ok)') }}>
                          {a.habitsOnly ? '—' : formatSigned(a.priceEffect)}
                        </td>
                        <td className="td-numeric">{a.habitsOnly ? '—' : formatSigned(a.quantityEffect)}</td>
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
