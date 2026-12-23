import { EvolutionChart } from '../components/EvolutionChart';
import ReportLayout from './ReportLayout';
import { getCategoryColor } from '../utils/colors';

// specs/059 (T04): mismo formato de periodo que EvolucionTemporalReport — ver
// reports.rs::temporal_date_format (groupBy cambia día/semana/mes/año, EvolutionChart solo
// reconoce "YYYY-MM-DD" por defecto).
function formatPeriodLabel(label: string): string {
  if (/^\d{4}-\d{2}-\d{2}$/.test(label)) {
    const d = new Date(`${label}T00:00:00`);
    return `${d.getDate()}/${d.getMonth() + 1}`;
  }
  if (/^\d{4}-\d{2}$/.test(label)) {
    const [y, m] = label.split('-');
    return new Date(Number(y), Number(m) - 1, 1).toLocaleDateString('es-ES', { month: 'short', year: '2-digit' });
  }
  if (/^\d{4}-W\d{2}$/.test(label)) {
    return label.replace('-W', ' S');
  }
  return label;
}

// specs/041-common-report-filters (US3, T015): evolución temporal del gasto de una categoría —
// requiere categoryId (backend devuelve un error de validación explícito si falta).
export default function EvolucionCategoriaReport() {
  return (
    <ReportLayout
      reportType="EvolucionCategoria"
      title="Evolución por Categoría"
      supportedFilters={[
        'categoryId', 'movementType', 'payerMemberId', 'incomeRecipientMemberId',
        'expenseBeneficiaryMemberId', 'providerId', 'locationId', 'establishmentType',
        'accountId', 'origin', 'validationStatus', 'reconciliationStatus', 'productText', 'groupBy',
      ]}
    >
      {({ chartData, tableData }) => {
        // specs/059 (T04): EvolucionCategoria siempre devuelve una única serie ("Gasto Total",
        // ver reports.rs::evolucion_categoria) — groupBy solo cambia la granularidad temporal.
        const points = (chartData[0]?.points ?? []).map(p => ({ label: p.label, value: p.value }));

        return (
          <>
            <div className="card">
              <div className="card-body">
                <EvolutionChart
                  data={points}
                  height={320}
                  color={getCategoryColor(7)}
                  formatLabel={formatPeriodLabel}
                />
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Periodo</th>
                    <th>Gasto Total</th>
                    <th>Tickets</th>
                  </tr>
                </thead>
                <tbody>
                  {tableData.map((row, i) => (
                    <tr key={i}>
                      <td>{String(row['Periodo'] ?? '')}</td>
                      <td className="td-numeric cell-strong">{Number(row['Gasto Total'] ?? 0).toFixed(2)} €</td>
                      <td className="td-numeric">{Number(row['Tickets'] ?? 0)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        );
      }}
    </ReportLayout>
  );
}
