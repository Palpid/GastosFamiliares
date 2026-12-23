import type { TopProductItem } from '../api/types';
import Icon from '../components/Icon';

interface TopProductsWidgetProps {
  data: TopProductItem[];
  loading?: boolean;
  error?: string | null;
}

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

export default function TopProductsWidget({ data, loading, error }: TopProductsWidgetProps) {
  const empty = !data || data.length === 0;

  return (
    <div className="widget widget-w2">
      <div className="widget-header">
        <h2 className="widget-title">Top Productos</h2>
      </div>
      <div className="widget-body">
        {loading && (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: '4px 0' }}>
            {[1, 2, 3, 4, 5].map(i => (
              <div key={i} style={{
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                padding: '6px 0',
              }}>
                <div style={{ width: 20, height: 14, background: 'var(--bg-sunken)', borderRadius: 3, animation: 'pulse 1.5s ease-in-out infinite' }} />
                <div style={{ flex: 1, height: 12, background: 'var(--bg-sunken)', borderRadius: 3, animation: 'pulse 1.5s ease-in-out infinite' }} />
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
            <Icon name="package" size={16} />
            Sin datos de productos
          </div>
        )}
        {!loading && !error && !empty && (
          <ol className="top-products-list">
            {data.slice(0, 10).map((item, i) => (
              <li key={i} className="top-products-item">
                <span className="top-products-rank" style={{ fontFamily: 'var(--font-display)' }}>
                  {i + 1}
                </span>
                <span className="top-products-name" style={{ fontFamily: 'var(--font-sans)' }}>
                  {item.productName}
                </span>
                <span className="top-products-qty">{item.quantity} uds</span>
                <span className="top-products-amount">{formatCurrency(item.totalAmount)}</span>
              </li>
            ))}
          </ol>
        )}
      </div>
    </div>
  );
}
