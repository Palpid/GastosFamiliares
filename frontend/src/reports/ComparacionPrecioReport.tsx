import { BarChart, Bar, Cell, XAxis, YAxis, CartesianGrid, Tooltip, ResponsiveContainer } from 'recharts';
import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

// specs/041-common-report-filters (US3, T015): precio medio de un artículo genérico comparado
// entre establecimientos — requiere genericArticleId.
export default function ComparacionPrecioReport() {
  return (
    <ReportLayout
      reportType="ComparacionPrecioArticulo"
      title="Comparación de Precio"
      supportedFilters={[
        'genericArticleId', 'categoryId', 'movementType', 'payerMemberId', 'incomeRecipientMemberId',
        'expenseBeneficiaryMemberId', 'providerId', 'locationId', 'establishmentType',
        'accountId', 'origin', 'validationStatus', 'reconciliationStatus', 'productText',
      ]}
    >
      {({ chartData, tableData }) => {
        const series = chartData[0];
        const chartRows = series
          ? series.points.map(p => ({ name: p.label, value: p.value }))
          : [];
        // specs/059-reports-visual-overhaul (T03): barra proporcional al máximo precio del
        // conjunto actual, mismo criterio que T02 — color por establecimiento, coherente entre
        // el gráfico y la tabla.
        const maxPrecio = tableData.reduce(
          (max, row) => Math.max(max, typeof row['Precio Medio'] === 'number' ? row['Precio Medio'] as number : 0),
          0,
        );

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
                    <YAxis dataKey="name" type="category" width={120} tick={{ fontSize: 12 }} />
                    <Tooltip formatter={(value) => `${Number(value).toFixed(2)} €`} />
                    <Bar dataKey="value" radius={[0, 4, 4, 0]} name="Precio Medio">
                      {chartRows.map((_, i) => (
                        <Cell key={i} fill={CHART_COLORS[i % CHART_COLORS.length]} />
                      ))}
                    </Bar>
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Establecimiento</th>
                    <th>Precio Medio</th>
                    <th>Cantidad</th>
                    <th>Tickets</th>
                  </tr>
                </thead>
                <tbody>
                  {tableData.map((row, i) => {
                    const precio = typeof row['Precio Medio'] === 'number' ? row['Precio Medio'] as number : null;
                    const pct = maxPrecio > 0 && precio !== null ? (precio / maxPrecio) * 100 : 0;
                    const color = CHART_COLORS[i % CHART_COLORS.length];
                    return (
                      <tr key={i}>
                        <td>
                          <div className="cell-strong">{String(row['Establecimiento'] ?? '')}</div>
                          <div className="bar-track" style={{ marginTop: 4 }}>
                            <div className="bar-fill" style={{ width: `${pct}%`, background: color }} />
                          </div>
                        </td>
                        <td className="td-numeric cell-strong">
                          {precio !== null ? `${precio.toFixed(2)} €` : '—'}
                        </td>
                        <td className="td-numeric">{Number(row['Cantidad'] ?? 0)}</td>
                        <td className="td-numeric">{Number(row['Tickets'] ?? 0)}</td>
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
