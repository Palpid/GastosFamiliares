import { PieChart, Pie, Cell, Tooltip, Legend, ResponsiveContainer } from 'recharts';
import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

export default function TopCategoriasReport() {
  return (
    <ReportLayout
      reportType="TopCategorias"
      title="Top Categorías"
      supportedFilters={[
        'movementType', 'payerMemberId', 'incomeRecipientMemberId', 'expenseBeneficiaryMemberId',
        'providerId', 'locationId', 'establishmentType', 'accountId', 'origin',
        'validationStatus', 'reconciliationStatus', 'categoryId', 'productText',
      ]}
    >
      {({ chartData, tableData }) => {
        // Build pie chart data from first series
        const series = chartData[0];
        const pieData = series
          ? series.points.map(p => ({ name: p.label, value: p.value }))
          : [];
        const totalAmount = pieData.reduce((sum, d) => sum + d.value, 0);

        return (
          <>
            <div className="card">
              <div className="card-body">
                <ResponsiveContainer width="100%" height={350}>
                  <PieChart>
                    <Pie
                      data={pieData}
                      cx="50%"
                      cy="50%"
                      outerRadius={120}
                      dataKey="value"
                      label={(props) => {
                        const name = String(props.name ?? '');
                        const pct = Number(props.percent ?? 0);
                        return `${name}: ${(pct * 100).toFixed(1)}%`;
                      }}
                      labelLine
                    >
                      {pieData.map((_, i) => (
                        <Cell key={i} fill={CHART_COLORS[i % CHART_COLORS.length]} />
                      ))}
                    </Pie>
                    <Tooltip formatter={(value) => `${Number(value).toFixed(2)} €`} />
                    <Legend />
                  </PieChart>
                </ResponsiveContainer>
              </div>
            </div>
            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th>Categoría</th>
                    <th>Importe</th>
                    <th>%</th>
                  </tr>
                </thead>
                <tbody>
                  {tableData.map((row, i) => {
                    const pct = totalAmount > 0
                      ? ((Number(row['Importe Total'] ?? 0) / totalAmount) * 100)
                      : 0;
                    return (
                      <tr key={i}>
                        <td>
                          <span style={{ display: 'inline-block', width: 10, height: 10, borderRadius: '50%', background: CHART_COLORS[i % CHART_COLORS.length], marginRight: 8 }} />
                          {String(row['Categoría'] ?? '')}
                        </td>
                        <td className="td-numeric">{Number(row['Importe Total'] ?? 0).toFixed(2)} €</td>
                        <td>
                          <div style={{ minWidth: 120, display: 'flex', alignItems: 'center', gap: 8 }}>
                            <div className="bar-track" style={{ flex: 1 }}>
                              <div className="bar-fill" style={{ width: `${pct}%`, background: CHART_COLORS[i % CHART_COLORS.length] }} />
                            </div>
                            <span style={{ fontSize: 12 }}>{pct.toFixed(1)}%</span>
                          </div>
                        </td>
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
