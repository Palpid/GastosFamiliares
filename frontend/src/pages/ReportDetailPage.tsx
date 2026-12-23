import { useParams } from 'react-router-dom';
import type { ReportType } from '../api/types';
import AportacionVsGastoReport from '../reports/AportacionVsGastoReport';
import EvolucionTemporalReport from '../reports/EvolucionTemporalReport';
import TopProductosReport from '../reports/TopProductosReport';
import TopCategoriasReport from '../reports/TopCategoriasReport';
import ConsumoArticuloReport from '../reports/ConsumoArticuloReport';
import IngresosGastosAhorroReport from '../reports/IngresosGastosAhorroReport';
import EvolucionCategoriaReport from '../reports/EvolucionCategoriaReport';
import ComparacionPrecioReport from '../reports/ComparacionPrecioReport';
import InformeProveedorReport from '../reports/InformeProveedorReport';

const VALID_TYPES: ReportType[] = [
  'AportacionVsGasto',
  'EvolucionTemporal',
  'TopProductos',
  'TopCategorias',
  'ConsumoArticulo',
  'IngresosGastosAhorro',
  'EvolucionCategoria',
  'ComparacionPrecioArticulo',
  'InformeProveedor',
];

const REPORT_COMPONENTS: Record<ReportType, React.ComponentType> = {
  AportacionVsGasto: AportacionVsGastoReport,
  EvolucionTemporal: EvolucionTemporalReport,
  TopProductos: TopProductosReport,
  TopCategorias: TopCategoriasReport,
  ConsumoArticulo: ConsumoArticuloReport,
  IngresosGastosAhorro: IngresosGastosAhorroReport,
  EvolucionCategoria: EvolucionCategoriaReport,
  ComparacionPrecioArticulo: ComparacionPrecioReport,
  InformeProveedor: InformeProveedorReport,
};

export default function ReportDetailPage() {
  const { type } = useParams<{ type: string }>();

  if (!type || !VALID_TYPES.includes(type as ReportType)) {
    return (
      <div className="report-page">
        <p>Informe no encontrado. <a href="/reports">Volver a informes</a></p>
      </div>
    );
  }

  const Component = REPORT_COMPONENTS[type as ReportType];
  if (!Component) {
    return (
      <div className="report-page">
        <p>Informe no encontrado. <a href="/reports">Volver a informes</a></p>
      </div>
    );
  }
  return <Component />;
}
