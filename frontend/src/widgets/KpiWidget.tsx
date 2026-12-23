/**
 * KpiWidget — métrica primaria ("Gasto del periodo") en `.kpi-hero` seguida de 3 KPIs
 * secundarias compactas en `.kpi-row` (T02/051: antes 4 cards idénticas sin jerarquía).
 * Uses CSS classes (.kpi-hero, .kpi-hero-value, .kpi-row, .kpi, .kpi--sm, .kpi-label,
 * .kpi-value, .kpi-meta, .kpi-accent, .kpi-warn, .kpi-duplicate, .kpi-interactive).
 */
import { useNavigate } from 'react-router-dom';
import type { DashboardSummaryResponse } from '../api/types';

interface KpiWidgetProps {
  data: DashboardSummaryResponse | null;
  loading?: boolean;
  error?: string | null;
}

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

/** Skeleton card shown during loading (secondary row) */
function SkeletonCard() {
  return (
    <div className="kpi kpi--sm" style={{ opacity: 0.6 }}>
      <div className="kpi-label">&nbsp;</div>
      <div className="kpi-value" style={{ fontSize: 16, opacity: 0.3 }}>—</div>
      <div className="kpi-meta">&nbsp;</div>
    </div>
  );
}

export default function KpiWidget({ data, loading, error }: KpiWidgetProps) {
  const navigate = useNavigate();

  if (error) {
    return (
      <div className="kpi">
        <div className="kpi-label">Error</div>
        <div className="kpi-value" style={{ fontSize: 14, color: 'var(--danger)' }}>{error}</div>
      </div>
    );
  }

  if (loading || !data) {
    return (
      <div>
        <div className="kpi-hero" style={{ opacity: 0.6 }}>
          <div className="kpi-label">&nbsp;</div>
          <div className="kpi-hero-value" style={{ opacity: 0.3 }}>—</div>
        </div>
        <div className="kpi-row">
          <SkeletonCard />
          <SkeletonCard />
          <SkeletonCard />
        </div>
      </div>
    );
  }

  const trend = data.changePercentage;

  return (
    <div>
      {/* Métrica primaria: lo primero que un usuario quiere ver al entrar */}
      <div className="kpi-hero kpi-accent">
        <div className="kpi-label">Gasto del periodo</div>
        <div className="kpi-hero-value">{formatCurrency(data.totalSpent)}</div>
        {trend !== null && (
          <div className={`kpi-meta ${trend >= 0 ? 'kpi-trend-up' : 'kpi-trend-down'}`}>
            {trend >= 0 ? '↑' : '↓'} {Math.abs(trend).toFixed(1)}% vs periodo anterior
          </div>
        )}
      </div>

      {/* KPIs secundarias: fila compacta, menor peso visual */}
      <div className="kpi-row">
        <div
          className={`kpi kpi--sm ${data.pendingCount > 0 ? 'kpi-warn kpi-interactive' : ''}`}
          onClick={() => data.pendingCount > 0 && navigate('/tickets?status=Pending')}
          role={data.pendingCount > 0 ? 'button' : undefined}
          tabIndex={data.pendingCount > 0 ? 0 : undefined}
        >
          <div className="kpi-label">Pendientes de revisión</div>
          <div className="kpi-value" style={{ color: data.pendingCount > 0 ? 'var(--warn)' : undefined }}>
            {data.pendingCount}
          </div>
          {data.pendingCount > 0 && (
            <div className="kpi-meta">
              {data.pendingCount === 1 ? 'ticket pendiente' : 'tickets pendientes'}
            </div>
          )}
        </div>

        <div className={`kpi kpi--sm ${data.duplicateCount > 0 ? 'kpi-duplicate' : ''}`}>
          <div className="kpi-label">Posibles duplicados</div>
          <div className="kpi-value" style={{ color: data.duplicateCount > 0 ? 'var(--duplicate)' : undefined }}>
            {data.duplicateCount}
          </div>
          {data.duplicateCount > 0 && (
            <div className="kpi-meta">revisar antes de eliminar</div>
          )}
        </div>

        <div className="kpi kpi--sm">
          <div className="kpi-label">Tickets validados</div>
          <div className="kpi-value">{data.validCount}</div>
          <div className="kpi-meta">de {data.totalCount} totales</div>
        </div>
      </div>
    </div>
  );
}
