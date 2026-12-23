import { BarChart, Bar, XAxis, YAxis, CartesianGrid, Tooltip, Legend, ResponsiveContainer } from 'recharts';
import ReportLayout from './ReportLayout';
import { CHART_COLORS } from '../utils/colors';

function fmtEur(value: unknown): string {
  return typeof value === 'number' ? `${value.toFixed(2)} €` : '—';
}

function fmtPct(value: unknown): string {
  return typeof value === 'number' ? `${(value * 100).toFixed(1)} %` : '—';
}

// specs/041-common-report-filters (US2, T011): informe de ingresos/gastos/ahorro — solo el
// periodo le aplica (FR-009/FR-010/FR-011), sin el resto de dimensiones del filtro común.
export default function IngresosGastosAhorroReport() {
  return (
    <ReportLayout reportType="IngresosGastosAhorro" title="Ingresos, Gastos y Ahorro">
      {({ chartData, tableData }) => {
        const row = (tableData[0] ?? {}) as Record<string, unknown>;

        const labels = [...new Set(chartData.flatMap(s => s.points.map(p => p.label)))];
        const chartRows = labels.map(label => {
          const point: Record<string, string | number> = { name: label };
          chartData.forEach(series => {
            const found = series.points.find(p => p.label === label);
            point[series.name] = found?.value ?? 0;
          });
          return point;
        });
        const seriesNames = chartData.map(s => s.name);

        return (
          <>
            <div className="report-stat-row" style={{ display: 'flex', gap: 16, flexWrap: 'wrap', marginBottom: 16 }}>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Ingresos</span>
                  <div className="stat-value">{fmtEur(row['Ingresos'])}</div>
                </div>
              </div>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Gastos</span>
                  <div className="stat-value">{fmtEur(row['Gastos'])}</div>
                </div>
              </div>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">Ahorro Neto</span>
                  <div
                    className="stat-value"
                    style={{ color: Number(row['Ahorro Neto'] ?? 0) >= 0 ? 'var(--ok)' : 'var(--danger)' }}
                  >
                    {fmtEur(row['Ahorro Neto'])}
                  </div>
                </div>
              </div>
              <div className="card" style={{ flex: '1 1 200px' }}>
                <div className="card-body">
                  <span className="card-subtitle">% Ahorro</span>
                  <div className="stat-value">{fmtPct(row['% Ahorro'])}</div>
                </div>
              </div>
            </div>

            <div className="card">
              <div className="card-body">
                <ResponsiveContainer width="100%" height={320}>
                  <BarChart data={chartRows} margin={{ top: 20, right: 30, left: 20, bottom: 5 }}>
                    <CartesianGrid strokeDasharray="3 3" />
                    <XAxis dataKey="name" />
                    <YAxis />
                    <Tooltip formatter={(value) => `${Number(value).toFixed(2)} €`} />
                    <Legend />
                    {seriesNames.map((name, i) => (
                      <Bar key={name} dataKey={name} fill={CHART_COLORS[i % CHART_COLORS.length]} radius={[4, 4, 0, 0]} />
                    ))}
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>

            <div className="table-wrap">
              <table className="table">
                <thead>
                  <tr>
                    <th></th>
                    <th>Actual</th>
                    <th>Periodo Anterior</th>
                    <th>Interanual</th>
                  </tr>
                </thead>
                <tbody>
                  <tr>
                    <td>Ingresos</td>
                    <td className="td-numeric">{fmtEur(row['Ingresos'])}</td>
                    <td className="td-numeric">{fmtEur(row['Ingresos (Periodo Anterior)'])}</td>
                    <td className="td-numeric">{fmtEur(row['Ingresos (Interanual)'])}</td>
                  </tr>
                  <tr>
                    <td>Gastos</td>
                    <td className="td-numeric">{fmtEur(row['Gastos'])}</td>
                    <td className="td-numeric">{fmtEur(row['Gastos (Periodo Anterior)'])}</td>
                    <td className="td-numeric">{fmtEur(row['Gastos (Interanual)'])}</td>
                  </tr>
                  <tr>
                    <td className="cell-strong">Ahorro Neto</td>
                    <td className="td-numeric cell-strong">{fmtEur(row['Ahorro Neto'])}</td>
                    <td className="td-numeric cell-strong">{fmtEur(row['Ahorro Neto (Periodo Anterior)'])}</td>
                    <td className="td-numeric cell-strong">{fmtEur(row['Ahorro Neto (Interanual)'])}</td>
                  </tr>
                </tbody>
              </table>
            </div>
          </>
        );
      }}
    </ReportLayout>
  );
}
