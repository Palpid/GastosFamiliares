import { EvolutionChart } from '../components/EvolutionChart';
import type { TemporalEvolutionItem } from '../api/types';
import Icon from '../components/Icon';

interface TemporalEvolutionWidgetProps {
  data: TemporalEvolutionItem[];
  loading?: boolean;
  error?: string | null;
}

export default function TemporalEvolutionWidget({ data, loading, error }: TemporalEvolutionWidgetProps) {
  const empty = !data || data.length === 0;

  const chartData = (data ?? []).map(item => ({
    label: item.date,
    value: item.amount,
  }));

  return (
    <div className="widget widget-w4">
      <div className="widget-header">
        <h2 className="widget-title">Evolución Temporal</h2>
      </div>
      <div className="widget-body">
        {loading && (
          <div style={{
            height: 220,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
          }}>
            <div style={{
              width: '80%',
              height: 120,
              background: 'var(--bg-sunken)',
              borderRadius: 'var(--r-md)',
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
            <Icon name="trendingUp" size={16} />
            Sin datos de evolución
          </div>
        )}
        {!loading && !error && !empty && (
          <EvolutionChart
            data={chartData}
            height={220}
            color="var(--accent)"
          />
        )}
      </div>
    </div>
  );
}
