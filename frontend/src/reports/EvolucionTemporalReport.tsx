import { EvolutionChart } from '../components/EvolutionChart';
import ReportLayout from './ReportLayout';
import { getCategoryColor } from '../utils/colors';

// specs/059 (T04): el backend agrupa el periodo con strftime según `groupBy` (día/semana/mes/
// año — ver reports.rs::temporal_date_format); EvolutionChart solo reconoce fechas ISO
// "YYYY-MM-DD" por defecto, así que aquí se cubren los otros 3 formatos posibles.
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

export default function EvolucionTemporalReport() {
  return (
    <ReportLayout
      reportType="EvolucionTemporal"
      title="Evolución Temporal"
      supportedFilters={[
        'movementType', 'payerMemberId', 'incomeRecipientMemberId', 'expenseBeneficiaryMemberId',
        'providerId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus', 'groupBy',
      ]}
    >
      {({ chartData, tableData }) => {
        // specs/059 (T04): EvolucionTemporal siempre devuelve una única serie ("Gasto Total",
        // ver reports.rs::evolucion_temporal) — groupBy solo cambia la granularidad temporal
        // (día/semana/mes/año), nunca añade series. Reusa EvolutionChart del Dashboard en vez
        // del LineChart genérico de recharts.
        const points = (chartData[0]?.points ?? []).map(p => ({ label: p.label, value: p.value }));

        return (
          <>
            <div className="card">
              <div className="card-body">
                <EvolutionChart
                  data={points}
                  height={320}
                  color={getCategoryColor(3)}
                  formatLabel={formatPeriodLabel}
                />
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Mes</th>
                    <th>Total</th>
                  </tr>
                </thead>
                <tbody>
                  {tableData.map((row, i) => (
                    <tr key={i}>
                      <td>{String(row['Periodo'] ?? '')}</td>
                      <td className="td-numeric cell-strong">{Number(row['Gasto Total'] ?? 0).toFixed(2)} €</td>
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
