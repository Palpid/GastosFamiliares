// === Informes — 6 sub-views ===
const ReportsPage = ({ subview = 'gasto-categoria', onNavigate }) => {
  const reports = [
    { id: 'gasto-categoria', label: 'Por categoría', icon: 'pieChart' },
    { id: 'gasto-proveedor', label: 'Por proveedor', icon: 'shoppingCart' },
    { id: 'evolucion', label: 'Evolución temporal', icon: 'trendingUp' },
    { id: 'productos', label: 'Top productos', icon: 'package' },
    { id: 'precios', label: 'Histórico de precios', icon: 'tag' },
    { id: 'miembros', label: 'Resumen por miembro', icon: 'users' },
  ];
  return (
    <>
      <PageHeader
        breadcrumb={[{ label: 'Informes' }, { label: reports.find(r => r.id === subview)?.label }]}
        title="Informes"
        actions={
          <>
            <PeriodPicker month={4} year={2026} onPrev={()=>{}} onNext={()=>{}} />
            <button className="btn btn-secondary"><Icon name="download" size={14} /> Exportar CSV</button>
          </>
        }
        onNavigate={onNavigate}
      />
      <div className="page-content">
        <div className="tab-bar">
          {reports.map(r => (
            <button key={r.id} className="tab" data-active={subview === r.id} onClick={() => onNavigate(`reports-${r.id}`)}>
              <Icon name={r.icon} size={12} /> {r.label}
            </button>
          ))}
        </div>
        {subview === 'gasto-categoria' && <ReportCategoria />}
        {subview === 'gasto-proveedor' && <ReportProveedor />}
        {subview === 'evolucion' && <ReportEvolucion />}
        {subview === 'productos' && <ReportProductos />}
        {subview === 'precios' && <ReportPrecios />}
        {subview === 'miembros' && <ReportMiembros />}
      </div>
    </>
  );
};

const ReportCategoria = () => {
  const data = [
    { name: 'Supermercado', value: 487.30, color: '#7da982' },
    { name: 'Combustible', value: 245.80, color: '#c8896a' },
    { name: 'Restaurantes', value: 184.50, color: '#a87b5a' },
    { name: 'Cafetería', value: 67.80, color: '#d4a574' },
    { name: 'Frutería', value: 89.40, color: '#a3b59a' },
    { name: 'Limpieza', value: 56.20, color: '#c5a380' },
    { name: 'Parking', value: 24.00, color: '#b8a890' },
  ];
  const total = data.reduce((a, b) => a + b.value, 0);
  return (
    <div style={{ display: 'grid', gridTemplateColumns: '1fr 2fr', gap: 16 }}>
      <div className="card">
        <div className="card-body" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', gap: 14 }}>
          <DonutChart data={data.map(d => ({ value: d.value, cat: { color: d.color, id: d.name } }))} size={220} />
          <div className="text-xs text-muted">Total {fmtEur(total)} en mayo 2026</div>
        </div>
      </div>
      <div className="card">
        <table className="table">
          <thead><tr><th>Categoría</th><th className="td-numeric">Importe</th><th className="td-numeric">% del total</th><th></th></tr></thead>
          <tbody>
            {data.sort((a,b)=>b.value-a.value).map(d => (
              <tr key={d.name} className="selectable">
                <td><span style={{ display: 'inline-flex', alignItems: 'center', gap: 8 }}><span style={{ width: 10, height: 10, borderRadius: 2, background: d.color }}></span>{d.name}</span></td>
                <td className="td-numeric tabular cell-strong">{fmtEur(d.value)}</td>
                <td className="td-numeric tabular text-muted">{((d.value/total)*100).toFixed(1)}%</td>
                <td>
                  <div className="bar-track" style={{ width: 100 }}>
                    <div className="bar-fill" style={{ width: `${(d.value/total)*100}%`, background: d.color }}></div>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};

const ReportProveedor = () => {
  const data = [
    { name: 'Mercadona', value: 412.50, tickets: 6 },
    { name: 'Repsol', value: 245.80, tickets: 3 },
    { name: 'Consum', value: 138.20, tickets: 2 },
    { name: 'Bar Pepe', value: 78.50, tickets: 4 },
    { name: 'Carrefour Express', value: 92.40, tickets: 1 },
    { name: 'Mercadolibre Hogar', value: 56.20, tickets: 1 },
  ];
  const max = Math.max(...data.map(d => d.value));
  return (
    <div className="card">
      <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
        {data.sort((a,b)=>b.value-a.value).map(d => (
          <div key={d.name} style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
            <span className="font-medium" style={{ width: 180 }}>{d.name}</span>
            <span className="text-muted text-xs" style={{ width: 70 }}>{d.tickets} tickets</span>
            <div className="bar-track" style={{ flex: 1, height: 14 }}>
              <div className="bar-fill" style={{ width: `${(d.value/max)*100}%`, background: 'var(--accent)' }}></div>
            </div>
            <span className="tabular font-semibold" style={{ width: 80, textAlign: 'right' }}>{fmtEur(d.value)}</span>
          </div>
        ))}
      </div>
    </div>
  );
};

const ReportEvolucion = () => {
  const data = [
    { label: 'Dic', value: 1820 }, { label: 'Ene', value: 1985 }, { label: 'Feb', value: 1640 },
    { label: 'Mar', value: 2100 }, { label: 'Abr', value: 1750 }, { label: 'May', value: 1158 },
  ];
  return (
    <div className="card">
      <div className="card-body">
        <LineChart data={data} maxValue={Math.max(...data.map(d => d.value))} />
      </div>
    </div>
  );
};

const ReportProductos = () => {
  const data = [
    { rank: 1, name: 'Coca-Cola Zero 2L', cat: 'Bebidas', count: 9, total: 19.35, avg: 2.15 },
    { rank: 2, name: 'Pan baguette Mercadona', cat: 'Panadería', count: 14, total: 6.30, avg: 0.45 },
    { rank: 3, name: 'Aceite Hacendado V.E. 1L', cat: 'Despensa', count: 3, total: 23.40, avg: 7.80 },
    { rank: 4, name: 'Yogur natural pack 4', cat: 'Lácteos', count: 8, total: 11.12, avg: 1.39 },
    { rank: 5, name: 'Pechuga pollo bandeja', cat: 'Carnes', count: 5, total: 27.25, avg: 5.45 },
    { rank: 6, name: 'Plátano Canarias', cat: 'Frutas', count: 12, total: 22.68, avg: 1.89 },
    { rank: 7, name: 'Café Marcilla 250g', cat: 'Despensa', count: 4, total: 9.60, avg: 2.40 },
  ];
  return (
    <div className="table-wrap">
      <table className="table">
        <thead><tr><th style={{width:30}}>#</th><th>Producto</th><th>Categoría</th><th className="td-numeric">Compras</th><th className="td-numeric">Gasto total</th><th className="td-numeric">Precio medio</th></tr></thead>
        <tbody>
          {data.map(d => (
            <tr key={d.rank} className="selectable">
              <td style={{ fontFamily: 'var(--font-display)', fontSize: 14, color: 'var(--ink-4)' }}>{d.rank}</td>
              <td className="cell-strong">{d.name}</td>
              <td><span className="chip">{d.cat}</span></td>
              <td className="td-numeric tabular">{d.count}</td>
              <td className="td-numeric tabular cell-strong">{fmtEur(d.total)}</td>
              <td className="td-numeric tabular text-muted">{fmtEur(d.avg)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

const ReportPrecios = () => {
  const series = [
    { date: 'Ene', value: 7.20 }, { date: 'Feb', value: 7.45 }, { date: 'Mar', value: 7.80 },
    { date: 'Abr', value: 7.80 }, { date: 'May', value: 8.10 },
  ];
  return (
    <div style={{ display: 'grid', gridTemplateColumns: '300px 1fr', gap: 16 }}>
      <div className="card">
        <div className="card-header"><span className="card-title">Productos seguidos</span></div>
        <div style={{ display: 'flex', flexDirection: 'column' }}>
          {['Aceite Hacendado V.E. 1L', 'Coca-Cola Zero 2L', 'Pan baguette', 'Café Marcilla 250g', 'Pollo bandeja'].map((n, i) => (
            <button key={n} className="hover-row" data-active={i === 0} style={{
              padding: '10px 14px', textAlign: 'left', fontSize: 13, borderBottom: '1px solid var(--line-soft)',
              background: i === 0 ? 'var(--bg-sunken)' : 'transparent', fontWeight: i === 0 ? 600 : 400,
            }}>{n}</button>
          ))}
        </div>
      </div>
      <div className="card">
        <div className="card-header">
          <span className="card-title">Aceite Hacendado V.E. 1L</span>
          <span className="text-muted text-xs" style={{ marginLeft: 'auto' }}>Variación: +12.5% en 5 meses</span>
        </div>
        <div className="card-body">
          <LineChart data={series} maxValue={9} />
        </div>
      </div>
    </div>
  );
};

const ReportMiembros = () => {
  return (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fit, minmax(280px, 1fr))', gap: 12 }}>
      {MEMBERS.filter(m => m.type === 'adulto').map(m => {
        const expense = TICKETS.reduce((a, t) => a + (t.expense || []).filter(e => e.memberId === m.id).reduce((b, e) => b + e.amount, 0), 0);
        const contribution = TICKETS.reduce((a, t) => a + (t.contribution || []).filter(c => c.memberId === m.id).reduce((b, c) => b + c.amount, 0), 0);
        const balance = contribution - expense;
        return (
          <div key={m.id} className="card">
            <div className="card-body">
              <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginBottom: 12 }}>
                <Avatar member={m} size="lg" />
                <div>
                  <div className="font-semibold">{m.name}</div>
                  <div className="text-xs text-muted">{m.email}</div>
                </div>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 8, fontSize: 13 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span className="text-muted">Gasto consumido</span>
                  <span className="tabular font-medium">{fmtEur(expense)}</span>
                </div>
                <div style={{ display: 'flex', justifyContent: 'space-between' }}>
                  <span className="text-muted">Aportación</span>
                  <span className="tabular font-medium">{fmtEur(contribution)}</span>
                </div>
                <div style={{ display: 'flex', justifyContent: 'space-between', paddingTop: 8, borderTop: '1px solid var(--line)' }}>
                  <span className="font-semibold">Saldo</span>
                  <span className="tabular font-bold" style={{ color: balance >= 0 ? 'var(--ok)' : 'var(--danger)' }}>
                    {balance >= 0 ? '+' : ''}{fmtEur(balance)}
                  </span>
                </div>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
};

Object.assign(window, { ReportsPage });
