import { DonutChart } from '../components/DonutChart';
import { getCategoryColor } from '../utils/colors';
import type { CategoryBreakdownItem } from '../api/types';
import Icon from '../components/Icon';

interface CategoryBreakdownWidgetProps {
  data: CategoryBreakdownItem[];
  loading?: boolean;
  error?: string | null;
}

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

export default function CategoryBreakdownWidget({ data, loading, error }: CategoryBreakdownWidgetProps) {
  const empty = !data || data.length === 0;

  const segments = (data ?? []).map(item => ({
    label: item.categoryName,
    value: item.amount,
    color: getCategoryColor(item.categoryId),
  }));

  return (
    <div className="widget widget-w2">
      <div className="widget-header">
        <h2 className="widget-title">Por Categoría</h2>
      </div>
      <div className="widget-body">
        {loading && (
          <div style={{ display: 'flex', justifyContent: 'center', alignItems: 'center', minHeight: 180 }}>
            <div style={{
              width: 140,
              height: 140,
              borderRadius: '50%',
              background: 'var(--bg-sunken)',
              animation: 'pulse 1.5s ease-in-out infinite',
            }} />
          </div>
        )}
        {!loading && error && (
          <div style={{ color: 'var(--danger)', fontSize: 13, textAlign: 'center', padding: 24 }}>
            {error}
          </div>
        )}
        {!loading && !error && empty && (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 8, color: 'var(--ink-3)', fontSize: 13, textAlign: 'center', padding: 24 }}>
            <Icon name="pieChart" size={16} />
            Sin datos de categorías
          </div>
        )}
        {!loading && !error && !empty && (
          <DonutChart
            segments={segments}
            centerLabel="total"
            showLegend={true}
            formatValue={formatCurrency}
          />
        )}
      </div>
    </div>
  );
}
