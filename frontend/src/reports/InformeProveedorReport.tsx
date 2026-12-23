import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

function statValue(chartData: { name: string; points: { label: string; value: number }[] }[], label: string): number | undefined {
  return chartData.find(s => s.name === 'Resumen')?.points.find(p => p.label === label)?.value;
}

// specs/041-common-report-filters (US3, T015): gasto total, nº de compras, importe medio y
// desglose por categoría/artículo de un proveedor — requiere providerId. Los totales viajan en
// la serie "Resumen" de chartData (reports.rs::informe_proveedor) para mantener table_data con
// una única forma de fila (desglose), consistente con la exportación CSV.
export default function InformeProveedorReport() {
  return (
    <ReportLayout
      reportType="InformeProveedor"
      title="Informe de Proveedor"
      supportedFilters={[
        'providerId', 'categoryId', 'movementType', 'payerMemberId', 'incomeRecipientMemberId',
        'expenseBeneficiaryMemberId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus', 'productText',
      ]}
    >
      {({ chartData, tableData }) => {
        const gastoTotal = statValue(chartData, 'Gasto Total');
        const numCompras = statValue(chartData, 'Nº Compras');
        const importeMedio = statValue(chartData, 'Importe Medio');
        // specs/059-reports-visual-overhaul (T02): el desglose ya llega ordenado por Importe
        // Total DESC (reports.rs::informe_proveedor) — barra proporcional al máximo de la página.
        const maxImporte = tableData.reduce((max, row) => Math.max(max, Number(row['Importe Total'] ?? 0)), 0);

        return (
          <>
            <div className="report-stat-row" style={{ display: 'flex', gap: 16, flexWrap: 'wrap', marginBottom: 16 }}>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Gasto Total</span>
                  <div className="stat-value">{(gastoTotal ?? 0).toFixed(2)} €</div>
                </div>
              </div>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Nº Compras</span>
                  <div className="stat-value">{numCompras ?? 0}</div>
                </div>
              </div>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Importe Medio</span>
                  <div className="stat-value">{(importeMedio ?? 0).toFixed(2)} €</div>
                </div>
              </div>
            </div>

            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>Artículo</th>
                    <th>Categoría</th>
                    <th>Cantidad</th>
                    <th>Importe Total</th>
                  </tr>
                </thead>
                <tbody>
                  {tableData.map((row, i) => {
                    const importe = Number(row['Importe Total'] ?? 0);
                    const pct = maxImporte > 0 ? (importe / maxImporte) * 100 : 0;
                    const color = CHART_COLORS[i % CHART_COLORS.length];
                    return (
                      <tr key={i}>
                        <td className="font-display">{i + 1}</td>
                        <td>
                          <div className="cell-strong">{String(row['Artículo'] ?? '')}</div>
                          <div className="bar-track" style={{ marginTop: 4 }}>
                            <div className="bar-fill" style={{ width: `${pct}%`, background: color }} />
                          </div>
                        </td>
                        <td className="cell-muted">{String(row['Categoría'] ?? '')}</td>
                        <td className="td-numeric">{Number(row['Cantidad'] ?? 0)}</td>
                        <td className="td-numeric cell-strong">{importe.toFixed(2)} €</td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </>
        );
      }}
    </ReportLayout>
  );
}
