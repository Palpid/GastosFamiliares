import { Link } from 'react-router-dom';
import type { ReportType } from '../api/types';
import { getCategoryColor } from '../utils/colors';

interface ReportCard {
  type: ReportType;
  title: string;
  description: string;
  icon: 'pie' | 'bar' | 'line' | 'scales' | 'grid';
  /** Índice fijo en la paleta de `getCategoryColor` — cada informe tiene su propia identidad de
   * color (specs/059, port del prototipo) en vez de `var(--accent)` uniforme para todos. */
  colorIndex: number;
}

const REPORTS: ReportCard[] = [
  {
    type: 'IngresosGastosAhorro',
    title: 'Ingresos, Gastos y Ahorro',
    description: 'Ahorro neto del periodo con comparación al mes anterior y al año anterior.',
    icon: 'line',
    colorIndex: 1,
  },
  {
    type: 'AportacionVsGasto',
    title: 'Aportación vs Gasto',
    description: 'Comparativa de aportaciones y gastos por miembro de la familia.',
    icon: 'scales',
    colorIndex: 2,
  },
  {
    type: 'EvolucionTemporal',
    title: 'Evolución Temporal',
    description: 'Evolución de gastos a lo largo del tiempo por meses.',
    icon: 'line',
    colorIndex: 3,
  },
  {
    type: 'TopProductos',
    title: 'Top Productos',
    description: 'Productos más comprados por cantidad e importe.',
    icon: 'bar',
    colorIndex: 4,
  },
  {
    type: 'TopCategorias',
    title: 'Top Categorías',
    description: 'Distribución de gastos por categoría.',
    icon: 'pie',
    colorIndex: 5,
  },
  {
    type: 'ConsumoArticulo',
    title: 'Consumo por Artículo',
    description: 'Consumo mensual detallado por artículo genérico.',
    icon: 'grid',
    colorIndex: 6,
  },
  {
    type: 'EvolucionCategoria',
    title: 'Evolución por Categoría',
    description: 'Evolución temporal del gasto en una categoría concreta.',
    icon: 'line',
    colorIndex: 7,
  },
  {
    type: 'ComparacionPrecioArticulo',
    title: 'Comparación de Precio',
    description: 'Precio medio de un artículo comparado entre establecimientos.',
    icon: 'bar',
    colorIndex: 8,
  },
  {
    type: 'InformeProveedor',
    title: 'Informe de Proveedor',
    description: 'Gasto total, nº de compras y desglose por categoría de un proveedor.',
    icon: 'grid',
    colorIndex: 9,
  },
];

function ReportSvgIcon({ icon, color }: { icon: ReportCard['icon']; color: string }) {
  const size = 24;

  switch (icon) {
    case 'pie':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <path d="M21.21 15.89A10 10 0 1 1 8 2.83" />
          <path d="M22 12A10 10 0 0 0 12 2v10z" />
        </svg>
      );
    case 'bar':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <line x1="12" y1="20" x2="12" y2="10" />
          <line x1="18" y1="20" x2="18" y2="4" />
          <line x1="6" y1="20" x2="6" y2="16" />
          <line x1="2" y1="20" x2="22" y2="20" />
        </svg>
      );
    case 'line':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <polyline points="22 12 18 12 15 21 9 3 6 12 2 12" />
        </svg>
      );
    case 'scales':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <line x1="12" y1="3" x2="12" y2="21" />
          <polyline points="1 12 5 8 9 12" />
          <polyline points="15 12 19 8 23 12" />
          <line x1="5" y1="8" x2="5" y2="20" />
          <line x1="19" y1="8" x2="19" y2="20" />
        </svg>
      );
    case 'grid':
      return (
        <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <rect x="3" y="3" width="7" height="7" />
          <rect x="14" y="3" width="7" height="7" />
          <rect x="3" y="14" width="7" height="7" />
          <rect x="14" y="14" width="7" height="7" />
        </svg>
      );
  }
}

export default function ReportsPage() {
  return (
    <div className="reports-landing">
      <div className="reports-landing-header">
        <h2>Informes</h2>
        <p className="reports-landing-desc">Selecciona un informe para ver los datos detallados con gráficos y exportación.</p>
      </div>
      <div className="reports-grid">
        {REPORTS.map(report => {
          const color = getCategoryColor(report.colorIndex);
          return (
            <Link
              key={report.type}
              to={`/reports/${report.type}`}
              className="card report-card-link"
              style={{ '--report-accent': color } as React.CSSProperties}
            >
              <div className="card-body">
                <ReportSvgIcon icon={report.icon} color={color} />
                <span className="card-title" style={{ marginTop: 8, display: 'block' }}>{report.title}</span>
                <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>{report.description}</span>
              </div>
            </Link>
          );
        })}
        {/* specs/041-common-report-filters (US4): no es un ReportType (no usa ReportLayout ni el
            filtro común), vive en su propia ruta fuera del array REPORTS. colorIndex sigue la
            numeración de REPORTS (10) para no repetir color con el último del array. */}
        <Link to="/reports/recurring" className="card report-card-link" style={{ '--report-accent': getCategoryColor(10) } as React.CSSProperties}>
          <div className="card-body">
            <ReportSvgIcon icon="grid" color={getCategoryColor(10)} />
            <span className="card-title" style={{ marginTop: 8, display: 'block' }}>Gastos Recurrentes</span>
            <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>Propuestas de suscripciones y cuotas detectadas automáticamente.</span>
          </div>
        </Link>
        {/* specs/042-personal-price-index: tampoco son ReportType — precio normalizado real, no
            el filtro común de informes. */}
        <Link to="/reports/price-evolution" className="card report-card-link" style={{ '--report-accent': getCategoryColor(11) } as React.CSSProperties}>
          <div className="card-body">
            <ReportSvgIcon icon="line" color={getCategoryColor(11)} />
            <span className="card-title" style={{ marginTop: 8, display: 'block' }}>Evolución de Precio</span>
            <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>Precio por unidad normalizada (€/Kg, €/L...) de un artículo, no el importe pagado.</span>
          </div>
        </Link>
        <Link to="/reports/spend-decomposition" className="card report-card-link" style={{ '--report-accent': getCategoryColor(12) } as React.CSSProperties}>
          <div className="card-body">
            <ReportSvgIcon icon="scales" color={getCategoryColor(12)} />
            <span className="card-title" style={{ marginTop: 8, display: 'block' }}>Gasto vs Precio</span>
            <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>Distingue si gastaste más por cantidad o porque subió el precio.</span>
          </div>
        </Link>
        <Link to="/reports/personal-ipc" className="card report-card-link" style={{ '--report-accent': getCategoryColor(13) } as React.CSSProperties}>
          <div className="card-body">
            <ReportSvgIcon icon="pie" color={getCategoryColor(13)} />
            <span className="card-title" style={{ marginTop: 8, display: 'block' }}>IPC Personal</span>
            <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>Tu propia inflación, con periodo base fijo y sustituciones señaladas.</span>
          </div>
        </Link>
        <Link to="/reports/establishment-comparison" className="card report-card-link" style={{ '--report-accent': getCategoryColor(14) } as React.CSSProperties}>
          <div className="card-body">
            <ReportSvgIcon icon="bar" color={getCategoryColor(14)} />
            <span className="card-title" style={{ marginTop: 8, display: 'block' }}>Comparación de Precio (normalizada)</span>
            <span className="card-subtitle" style={{ marginTop: 4, display: 'block' }}>Precio real por unidad de un artículo entre establecimientos.</span>
          </div>
        </Link>
      </div>
    </div>
  );
}
