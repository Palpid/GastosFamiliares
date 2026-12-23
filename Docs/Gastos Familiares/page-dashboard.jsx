// === Dashboard ===
const Dashboard = ({ onNavigate }) => {
  const [editMode, setEditMode] = React.useState(false);
  const validatedTickets = TICKETS.filter(t => t.status === 'validated');
  const pendingCount = TICKETS.filter(t => t.status === 'pending').length;
  const dupeCount = TICKETS.filter(t => t.status === 'duplicate').length;
  const totalMonth = validatedTickets.reduce((a, t) => a + t.total, 0);
  const lastMonth = totalMonth * 0.87;
  const variation = ((totalMonth - lastMonth) / lastMonth) * 100;

  // gasto por categoría
  const byCat = {};
  validatedTickets.forEach(t => {
    (t.lines || []).forEach(l => {
      const c = l.category || 'c2';
      byCat[c] = (byCat[c] || 0) + l.total;
    });
    if ((t.lines || []).length === 0) {
      byCat['c2'] = (byCat['c2'] || 0) + t.total * 0.6;
      byCat['c5'] = (byCat['c5'] || 0) + t.total * 0.2;
      byCat['c8'] = (byCat['c8'] || 0) + t.total * 0.2;
    }
  });
  const catTotal = Object.values(byCat).reduce((a, b) => a + b, 0);
  const catData = Object.entries(byCat)
    .map(([id, v]) => ({ cat: getCategory(id), value: v, pct: v / catTotal }))
    .filter(d => d.cat)
    .sort((a, b) => b.value - a.value);

  // Aportación vs gasto
  const memberStats = MEMBERS.filter(m => m.type === 'adulto').map(m => {
    const expense = validatedTickets.reduce((a, t) =>
      a + (t.expense || []).filter(e => e.memberId === m.id).reduce((b, e) => b + e.amount, 0), 0);
    const contribution = validatedTickets.reduce((a, t) =>
      a + (t.contribution || []).filter(c => c.memberId === m.id).reduce((b, c) => b + c.amount, 0), 0);
    return { member: m, expense, contribution };
  });
  const memberMax = Math.max(...memberStats.flatMap(s => [s.expense, s.contribution]));

  // Top productos
  const topProducts = [
    { name: 'Aceite oliva V.E. Hacendado 1L', value: 23.40, count: 3 },
    { name: 'Coca-Cola Zero 2L', value: 19.35, count: 9 },
    { name: 'Pechuga pollo bandeja', value: 16.35, count: 3 },
    { name: 'Detergente Colón', value: 9.75, count: 1 },
    { name: 'Café Marcilla 250g', value: 9.60, count: 4 },
  ];

  // Evolución
  const evolutionData = [
    { label: 'Dic', value: 1820 },
    { label: 'Ene', value: 1985 },
    { label: 'Feb', value: 1640 },
    { label: 'Mar', value: 2100 },
    { label: 'Abr', value: 1750 },
    { label: 'May', value: totalMonth },
  ];
  const maxEvol = Math.max(...evolutionData.map(d => d.value));

  return (
    <>
      <PageHeader
        breadcrumb={[{ label: 'Dashboard' }]}
        title="Dashboard"
        actions={
          <>
            <PeriodPicker month={4} year={2026} onPrev={() => {}} onNext={() => {}} />
            <button className={`btn ${editMode ? 'btn-primary' : 'btn-secondary'}`} onClick={() => setEditMode(!editMode)}>
              <Icon name="edit" size={14} /> {editMode ? 'Hecho' : 'Editar'}
            </button>
          </>
        }
        onNavigate={onNavigate}
      />
      <div className="page-content">
        {/* KPIs */}
        <div className="kpi-grid">
          <div className="kpi">
            <div className="kpi-label">Gasto del periodo</div>
            <div className="kpi-value">{fmtEur(totalMonth)}</div>
            <div className={`kpi-meta ${variation > 0 ? 'kpi-trend-up' : 'kpi-trend-down'}`}>
              <Icon name={variation > 0 ? 'arrowUp' : 'arrowDown'} size={12} />
              {Math.abs(variation).toFixed(1)}% vs mes anterior
            </div>
          </div>
          <div className="kpi" style={{ cursor: 'pointer' }} onClick={() => onNavigate('tickets-pending')}>
            <div className="kpi-label">Pendientes de revisión</div>
            <div className="kpi-value" style={{ color: 'var(--warn)' }}>{pendingCount}</div>
            <div className="kpi-meta">Requieren validación →</div>
          </div>
          <div className="kpi" style={{ cursor: 'pointer' }}>
            <div className="kpi-label">Posibles duplicados</div>
            <div className="kpi-value" style={{ color: 'var(--duplicate)' }}>{dupeCount}</div>
            <div className="kpi-meta">Revisar antes de eliminar</div>
          </div>
          <div className="kpi">
            <div className="kpi-label">Tickets validados</div>
            <div className="kpi-value">{validatedTickets.length}</div>
            <div className="kpi-meta">de {TICKETS.length} totales</div>
          </div>
        </div>

        {/* Charts row */}
        <div className="dashboard-grid">
          {/* Pie - Gasto por categoría */}
          <div className="widget widget-w2">
            <div className="widget-header">
              <span className="widget-title">Gasto por categoría</span>
              {editMode && <span className="drag-handle"><Icon name="grip" size={14} /></span>}
            </div>
            <div className="widget-body" style={{ display: 'flex', alignItems: 'center', gap: 20 }}>
              <DonutChart data={catData} />
              <div style={{ flex: 1, display: 'flex', flexDirection: 'column', gap: 8 }}>
                {catData.slice(0, 6).map(d => (
                  <div key={d.cat.id} style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 12 }}>
                    <span style={{ width: 10, height: 10, borderRadius: 2, background: d.cat.color, flexShrink: 0 }}></span>
                    <span style={{ flex: 1, color: 'var(--ink-2)' }}>{d.cat.name}</span>
                    <span className="tabular font-medium">{fmtEur(d.value)}</span>
                    <span className="text-muted text-xs" style={{ width: 36, textAlign: 'right' }}>{(d.pct * 100).toFixed(0)}%</span>
                  </div>
                ))}
              </div>
            </div>
          </div>

          {/* Bars - Aportación vs gasto */}
          <div className="widget widget-w2">
            <div className="widget-header">
              <span className="widget-title">Aportación vs gasto por miembro</span>
              {editMode && <span className="drag-handle"><Icon name="grip" size={14} /></span>}
            </div>
            <div className="widget-body" style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
              {memberStats.map(s => (
                <div key={s.member.id}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginBottom: 6 }}>
                    <Avatar member={s.member} size="sm" />
                    <span className="font-medium">{s.member.name}</span>
                    <span className="text-muted text-xs" style={{ marginLeft: 'auto' }}>
                      saldo {fmtEur(s.contribution - s.expense)}
                    </span>
                  </div>
                  <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 11.5 }}>
                      <span style={{ width: 50, color: 'var(--ink-3)' }}>Gasto</span>
                      <div className="bar-track" style={{ flex: 1 }}>
                        <div className="bar-fill" style={{ width: `${(s.expense / memberMax) * 100}%`, background: s.member.color, opacity: 0.7 }}></div>
                      </div>
                      <span className="tabular font-medium" style={{ width: 70, textAlign: 'right' }}>{fmtEur(s.expense)}</span>
                    </div>
                    <div style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 11.5 }}>
                      <span style={{ width: 50, color: 'var(--ink-3)' }}>Aporta</span>
                      <div className="bar-track" style={{ flex: 1 }}>
                        <div className="bar-fill" style={{ width: `${(s.contribution / memberMax) * 100}%`, background: s.member.color }}></div>
                      </div>
                      <span className="tabular font-medium" style={{ width: 70, textAlign: 'right' }}>{fmtEur(s.contribution)}</span>
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>

          {/* Top productos */}
          <div className="widget widget-w2">
            <div className="widget-header">
              <span className="widget-title">Top productos</span>
            </div>
            <div className="widget-body" style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              {topProducts.map((p, i) => (
                <div key={i} style={{ display: 'flex', alignItems: 'center', gap: 10, fontSize: 13 }}>
                  <span style={{ width: 18, color: 'var(--ink-4)', fontFamily: 'var(--font-display)', fontSize: 14 }}>{i + 1}</span>
                  <span style={{ flex: 1 }}>{p.name}</span>
                  <span className="text-muted text-xs">×{p.count}</span>
                  <span className="tabular font-medium" style={{ width: 70, textAlign: 'right' }}>{fmtEur(p.value)}</span>
                </div>
              ))}
            </div>
          </div>

          {/* Pendientes recientes */}
          <div className="widget widget-w2">
            <div className="widget-header">
              <span className="widget-title">Tickets que requieren atención</span>
              <button className="btn btn-ghost btn-sm" style={{ marginLeft: 'auto' }} onClick={() => onNavigate('tickets-pending')}>
                Ver todos <Icon name="arrowRight" size={12} />
              </button>
            </div>
            <div className="widget-body" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
              {TICKETS.filter(t => t.status === 'pending' || t.status === 'duplicate' || t.status === 'rejected').slice(0, 4).map(t => {
                const prov = getProvider(t.providerId);
                return (
                  <button key={t.id} className="ticket-row-mini" onClick={() => onNavigate(`ticket/${t.id}`)} style={{
                    display: 'flex', alignItems: 'center', gap: 10, padding: '8px 0',
                    borderBottom: '1px solid var(--line-soft)', textAlign: 'left', width: '100%',
                  }}>
                    <StatusBadge status={t.status} />
                    <span style={{ flex: 1, fontSize: 13 }}>{prov?.name || 'Manual'}</span>
                    <span className="text-muted text-xs">{fmtDateShort(t.date)}</span>
                    <span className="tabular font-medium" style={{ width: 70, textAlign: 'right' }}>{fmtEur(t.total)}</span>
                  </button>
                );
              })}
            </div>
          </div>

          {/* Evolution */}
          <div className="widget widget-w4">
            <div className="widget-header">
              <span className="widget-title">Evolución temporal — últimos 6 meses</span>
            </div>
            <div className="widget-body">
              <LineChart data={evolutionData} maxValue={maxEvol} />
            </div>
          </div>
        </div>
      </div>
    </>
  );
};

// === Donut Chart ===
const DonutChart = ({ data, size = 140 }) => {
  const r = 50, cx = 70, cy = 70, sw = 18;
  const total = data.reduce((a, d) => a + d.value, 0);
  let accum = 0;
  const C = 2 * Math.PI * r;
  return (
    <svg width={size} height={size} viewBox="0 0 140 140">
      <circle cx={cx} cy={cy} r={r} fill="none" stroke="var(--bg-sunken)" strokeWidth={sw} />
      {data.map((d, i) => {
        const len = (d.value / total) * C;
        const off = -accum;
        accum += len;
        return (
          <circle
            key={i}
            cx={cx} cy={cy} r={r}
            fill="none" stroke={d.cat.color} strokeWidth={sw}
            strokeDasharray={`${len} ${C - len}`}
            strokeDashoffset={off}
            transform={`rotate(-90 ${cx} ${cy})`}
          />
        );
      })}
      <text x={cx} y={cy - 4} textAnchor="middle" style={{ fontFamily: 'var(--font-display)', fontSize: 18, fontWeight: 500, fill: 'var(--ink-1)' }}>
        {fmtEur(total).replace(/\,\d+/, '').replace('€', '')}€
      </text>
      <text x={cx} y={cy + 12} textAnchor="middle" style={{ fontSize: 10, fill: 'var(--ink-3)' }}>
        Total
      </text>
    </svg>
  );
};

// === Line chart ===
const LineChart = ({ data, maxValue }) => {
  const w = 800, h = 180, pad = { l: 50, r: 10, t: 10, b: 28 };
  const innerW = w - pad.l - pad.r;
  const innerH = h - pad.t - pad.b;
  const xStep = innerW / (data.length - 1);
  const yScale = (v) => innerH - (v / maxValue) * innerH;
  const points = data.map((d, i) => `${pad.l + i * xStep},${pad.t + yScale(d.value)}`).join(' ');
  const areaPoints = points + ` ${pad.l + (data.length - 1) * xStep},${pad.t + innerH} ${pad.l},${pad.t + innerH}`;
  return (
    <svg width="100%" viewBox={`0 0 ${w} ${h}`} style={{ display: 'block' }}>
      <defs>
        <linearGradient id="lineGrad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="var(--accent)" stopOpacity="0.18" />
          <stop offset="100%" stopColor="var(--accent)" stopOpacity="0" />
        </linearGradient>
      </defs>
      {[0, 0.25, 0.5, 0.75, 1].map((p, i) => (
        <g key={i}>
          <line x1={pad.l} x2={pad.l + innerW} y1={pad.t + p * innerH} y2={pad.t + p * innerH} stroke="var(--line-soft)" />
          <text x={pad.l - 8} y={pad.t + p * innerH + 4} textAnchor="end" style={{ fontSize: 10, fill: 'var(--ink-4)' }}>
            {Math.round(maxValue * (1 - p) / 100) * 100}
          </text>
        </g>
      ))}
      <polygon points={areaPoints} fill="url(#lineGrad)" />
      <polyline points={points} fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" />
      {data.map((d, i) => (
        <g key={i}>
          <circle cx={pad.l + i * xStep} cy={pad.t + yScale(d.value)} r="4" fill="var(--bg-elev)" stroke="var(--accent)" strokeWidth="2" />
          <text x={pad.l + i * xStep} y={h - 8} textAnchor="middle" style={{ fontSize: 11, fill: 'var(--ink-3)' }}>{d.label}</text>
          <text x={pad.l + i * xStep} y={pad.t + yScale(d.value) - 10} textAnchor="middle" style={{ fontSize: 10, fill: 'var(--ink-2)', fontWeight: 600 }}>
            {Math.round(d.value)}
          </text>
        </g>
      ))}
    </svg>
  );
};

Object.assign(window, { Dashboard, DonutChart, LineChart });
