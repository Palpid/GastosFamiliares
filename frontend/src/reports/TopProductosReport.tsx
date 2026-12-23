import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer } from 'recharts';
import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

export default function TopProductosReport() {
  return (
    <ReportLayout
      reportType="TopProductos"
      title="Top Productos"
      supportedFilters={[
        'movementType', 'payerMemberId', 'incomeRecipientMemberId', 'expenseBeneficiaryMemberId',
        'providerId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus', 'categoryId', 'productText',
      ]}
    >
      {({ chartData, tableData }) => {
        // Build horizontal bar chart data from first series
        const series = chartData[0];
        const chartRows = series
          ? series.points.map(p => ({ name: p.label, value: p.value }))
          : [];
        // specs/059-reports-visual-overhaul (T02): barra proporcional al máximo importe de la
        // página, igual que el patrón de TopProductsWidget/ReportProveedor del prototipo.
        const maxImporte = tableData.reduce((max, row) => Math.max(max, Number(row['Importe Total'] ?? 0)), 0);

        return (
          <>
            <div className="card">
              <div className="card-body">
                <ResponsiveContainer width="100%" height={Math.max(300, chartRows.length * 40)}>
                  <BarChart
                    data={chartRows}
                    layout="vertical"
                    margin={{ top: 20, right: 30, left: 100, bottom: 5 }}
                  >
                    <CartesianGrid strokeDasharray="3 3" />
                    <XAxis type="number" />
                    <YAxis dataKey="name" type="category" width={90} tick={{ fontSize: 12 }} />
                    <Tooltip formatter={(value) => `${Number(value).toFixed(2)} €`} />
                    <Bar dataKey="value" fill={CHART_COLORS[0]} radius={[0, 4, 4, 0]} name="Importe" />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>#</th>
                    <th>Producto</th>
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
                          <div className="cell-strong">{String(row['Producto'] ?? '')}</div>
                          <div className="bar-track" style={{ marginTop: 4 }}>
                            <div className="bar-fill" style={{ width: `${pct}%`, background: color }} />
                          </div>
                        </td>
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
