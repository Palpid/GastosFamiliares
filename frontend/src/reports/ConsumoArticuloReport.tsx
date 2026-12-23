import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

// specs/059-reports-visual-overhaul (T02): forma fija (Artículo/Categoría/Importe
// Total/Cantidad/Tickets, reports.rs::consumo_articulo) ya ordenada por Importe Total DESC —
// lista rankeada con barra, en vez del renderer de columnas dinámicas anterior.
export default function ConsumoArticuloReport() {
  return (
    <ReportLayout
      reportType="ConsumoArticulo"
      title="Consumo por Artículo"
      supportedFilters={[
        'movementType', 'payerMemberId', 'incomeRecipientMemberId', 'expenseBeneficiaryMemberId',
        'providerId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus', 'categoryId', 'productText', 'genericArticleId',
      ]}
    >
      {({ tableData }) => {
        const maxImporte = tableData.reduce((max, row) => Math.max(max, Number(row['Importe Total'] ?? 0)), 0);

        return (
          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>#</th>
                  <th>Artículo</th>
                  <th>Categoría</th>
                  <th>Tickets</th>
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
                      <td className="td-numeric">{Number(row['Tickets'] ?? 0)}</td>
                      <td className="td-numeric">{Number(row['Cantidad'] ?? 0)}</td>
                      <td className="td-numeric cell-strong">{importe.toFixed(2)} €</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        );
      }}
    </ReportLayout>
  );
}
