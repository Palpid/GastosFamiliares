import { type ReactNode, useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import toast from 'react-hot-toast';
import PeriodSelector from '../components/PeriodSelector';
import { reports } from '../api/client';
import type { ReportType, ReportFilterParams } from '../api/types';
import ReportFilterBar, { type ReportFilterField } from './ReportFilterBar';
import { useReportFilters } from './useReportFilters';
import EmptyState from '../components/EmptyState';

interface ReportLayoutProps {
  reportType: ReportType;
  title: string;
  children: (data: {
    chartData: { name: string; points: { label: string; value: number }[] }[];
    tableData: Record<string, unknown>[];
    // specs/041-common-report-filters (US1, FR-007): navega al detalle de tickets que componen
    // el total agregado que el usuario pulsó, con los mismos filtros ya aplicados.
    goToDetail: (extra?: ReportFilterParams) => void;
  }) => ReactNode;
  // specs/041-common-report-filters (US1, FR-001/FR-005): qué filtros de los 15 posibles le
  // aplican a este informe concreto — los demás no se renderizan, pero sus valores en la URL se
  // conservan intactos para cuando el usuario navegue a un informe donde sí apliquen.
  supportedFilters?: ReportFilterField[];
}

// specs/041-common-report-filters FR-002: sin fechas en la URL, el periodo siempre es el mes
// actual — nunca se recuerda una preferencia de una visita anterior.
function getDefaultPeriod() {
  const now = new Date();
  const year = now.getFullYear();
  const month = now.getMonth();
  const fromDate = `${year}-${String(month + 1).padStart(2, '0')}-01`;
  const lastDay = new Date(year, month + 1, 0).getDate();
  const toDate = `${year}-${String(month + 1).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`;
  return { fromDate, toDate };
}

export default function ReportLayout({ reportType, title, children, supportedFilters = [] }: ReportLayoutProps) {
  const [filters, setFilters, resetAll] = useReportFilters();
  const navigate = useNavigate();
  const [chartData, setChartData] = useState<{ name: string; points: { label: string; value: number }[] }[]>([]);
  const [tableData, setTableData] = useState<Record<string, unknown>[]>([]);
  const [hasData, setHasData] = useState(false);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);

  const defaultPeriod = getDefaultPeriod();
  const fromDate = filters.fromDate ?? defaultPeriod.fromDate;
  const toDate = filters.toDate ?? defaultPeriod.toDate;

  const supportedValues: ReportFilterParams = { fromDate, toDate };
  for (const key of supportedFilters) {
    const v = filters[key];
    if (v !== undefined) (supportedValues as Record<string, unknown>)[key] = v;
  }

  useEffect(() => {
    setLoading(true);
    setError(null);
    reports.getReport(reportType, supportedValues)
      .then(response => {
        setChartData(response.chartData);
        setTableData(response.tableData);
        setHasData(response.hasData);
        setLoading(false);
        setLoaded(true);
      })
      .catch(err => {
        setError(err.message || 'Error al cargar el informe');
        setLoading(false);
        toast.error('Error al cargar el informe');
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [reportType, JSON.stringify(supportedValues)]);

  const handlePeriodChange = (newFrom: string, newTo: string) => {
    setFilters({ ...filters, fromDate: newFrom, toDate: newTo });
  };

  const handleFilterChange = (next: ReportFilterParams) => {
    setFilters({ ...filters, ...next });
  };

  const handleReset = () => resetAll();

  const goToDetail = (extra?: ReportFilterParams) => {
    const params = new URLSearchParams();
    const merged = { ...supportedValues, ...extra };
    for (const [k, v] of Object.entries(merged)) {
      if (v === undefined || v === null || v === '') continue;
      params.set(k, String(v));
    }
    navigate(`/tickets?${params.toString()}`);
  };

  const handleExportCsv = () => {
    reports.exportCsv(reportType, supportedValues)
      .then(blob => {
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = `${reportType}_${fromDate}_${toDate}.csv`;
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        URL.revokeObjectURL(url);
        toast.success('CSV descargado');
      })
      .catch(err => {
        toast.error(err.message || 'Error al exportar CSV');
      });
  };

  return (
    <div className="report-page">
      <div className="page-header">
        <div style={{ flex: 1, minWidth: 0 }}>
          <nav className="breadcrumb">
            <Link to="/reports" className="breadcrumb-item">Informes</Link>
            <span className="breadcrumb-sep">/</span>
            <span className="breadcrumb-current">{title}</span>
          </nav>
          <h1 className="page-title" style={{ marginTop: 4 }}>{title}</h1>
        </div>
        <div className="report-actions">
          <PeriodSelector
            fromDate={fromDate}
            toDate={toDate}
            onChange={handlePeriodChange}
          />
          <button className="btn btn-sm btn-secondary" onClick={handleExportCsv}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
              <path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4" />
              <polyline points="7 10 12 15 17 10" />
              <line x1="12" y1="15" x2="12" y2="3" />
            </svg>
            Exportar CSV
          </button>
        </div>
      </div>

      {/* FR-001/FR-003: siempre visible, nunca en un menú que haya que reabrir. */}
      <ReportFilterBar
        value={filters}
        onChange={handleFilterChange}
        fields={supportedFilters}
        onReset={handleReset}
      />

      {loading && !loaded && (
        <div className="report-loading">Cargando informe...</div>
      )}

      {error && (
        <div className="report-error">Error: {error}</div>
      )}

      {loaded && !loading && !hasData && (
        <EmptyState icon="search" title="No hay datos para los filtros seleccionados." />
      )}

      {loaded && !loading && hasData && (
        <div className="report-content">
          {children({ chartData, tableData, goToDetail })}
        </div>
      )}
    </div>
  );
}
