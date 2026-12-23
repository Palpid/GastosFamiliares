// === Tickets list ===
const TicketsPage = ({ variant = 'all', onNavigate }) => {
  const [filtersCollapsed, setFiltersCollapsed] = React.useState(false);
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [search, setSearch] = React.useState('');
  const [statusFilter, setStatusFilter] = React.useState(
    variant === 'pending' ? ['pending'] : variant === 'manual' ? [] : []
  );
  const [providerFilter, setProviderFilter] = React.useState('');

  let filtered = TICKETS.slice();
  if (variant === 'pending') filtered = filtered.filter(t => t.status === 'pending' || t.status === 'rejected' || t.status === 'duplicate');
  if (variant === 'manual') filtered = filtered.filter(t => t.method === 'manual');
  if (statusFilter.length) filtered = filtered.filter(t => statusFilter.includes(t.status));
  if (providerFilter) filtered = filtered.filter(t => t.providerId === providerFilter);
  if (search) {
    const q = search.toLowerCase();
    filtered = filtered.filter(t => {
      const p = getProvider(t.providerId);
      return (p?.name.toLowerCase().includes(q)) || t.ticketNum.toLowerCase().includes(q);
    });
  }

  const breadcrumb = [
    { label: 'Tickets', route: 'tickets' },
    { label: variant === 'pending' ? 'Pendientes' : variant === 'manual' ? 'Gastos manuales' : 'Todos' },
  ];
  const title = variant === 'pending' ? 'Pendientes de revisión' :
                variant === 'manual' ? 'Gastos manuales' : 'Tickets';

  return (
    <>
      <PageHeader
        breadcrumb={breadcrumb}
        title={title}
        actions={
          <>
            <button className="btn btn-secondary" onClick={() => setFiltersCollapsed(!filtersCollapsed)}>
              <Icon name="filter" size={14} />
              {filtersCollapsed ? 'Mostrar filtros' : 'Ocultar filtros'}
            </button>
            <button className="btn btn-primary" onClick={() => setDrawerOpen(true)}>
              <Icon name="plus" size={14} /> Nuevo gasto manual
            </button>
          </>
        }
        onNavigate={onNavigate}
      />
      <div className="page-content">
        <div className="filter-layout" data-filters-collapsed={filtersCollapsed}>
          <aside className="filter-panel">
            <div className="filter-panel-header">Filtros</div>

            <div className="field">
              <label className="label">Búsqueda</label>
              <input className="input input-search" placeholder="Proveedor, nº ticket..." value={search} onChange={(e) => setSearch(e.target.value)} />
            </div>

            <div className="field">
              <label className="label">Rango de fechas</label>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <input className="input" type="date" defaultValue="2026-04-01" />
                <input className="input" type="date" defaultValue="2026-05-31" />
              </div>
            </div>

            <div className="field">
              <label className="label">Proveedor</label>
              <select className="select" value={providerFilter} onChange={(e) => setProviderFilter(e.target.value)}>
                <option value="">Todos</option>
                {PROVIDERS.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
              </select>
            </div>

            <div className="field">
              <label className="label">Categoría</label>
              <select className="select"><option>Todas</option>{CATEGORIES.filter(c => !c.parent).map(c => <option key={c.id}>{c.name}</option>)}</select>
            </div>

            <div className="field">
              <label className="label">Miembro</label>
              <select className="select"><option>Todos</option>{MEMBERS.map(m => <option key={m.id}>{m.name}</option>)}</select>
            </div>

            <div className="field">
              <label className="label">Estado</label>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                {['pending','validated','rejected','voided','duplicate'].map(s => (
                  <label key={s} style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13, cursor: 'pointer' }}>
                    <input type="checkbox" checked={statusFilter.includes(s)} onChange={(e) => {
                      setStatusFilter(e.target.checked ? [...statusFilter, s] : statusFilter.filter(x => x !== s));
                    }} />
                    <StatusBadge status={s} />
                  </label>
                ))}
              </div>
            </div>

            <button className="clear-btn" onClick={() => { setSearch(''); setStatusFilter([]); setProviderFilter(''); }}>
              Limpiar filtros
            </button>
          </aside>

          <div className="table-wrap">
            <table className="table">
              <thead>
                <tr>
                  <th>Fecha</th>
                  <th>Proveedor / Local</th>
                  <th>Nº ticket</th>
                  <th className="td-numeric">Total</th>
                  <th>Miembro</th>
                  <th>Método</th>
                  <th>Estado</th>
                  <th></th>
                </tr>
              </thead>
              <tbody>
                {filtered.map(t => {
                  const prov = getProvider(t.providerId);
                  const loc = getLocale(t.localId);
                  const m = getMember(t.registeredBy);
                  return (
                    <tr key={t.id} className="selectable" onClick={() => onNavigate(`ticket/${t.id}`)}>
                      <td>
                        <div className="cell-strong">{fmtDate(t.date)}</div>
                        <div className="text-muted text-xs">{t.time}</div>
                      </td>
                      <td>
                        <div className="cell-strong">{prov?.name || (t.description || 'Manual')}</div>
                        {loc && <div className="text-muted text-xs">{loc.name}</div>}
                      </td>
                      <td className="td-mono cell-muted">{t.ticketNum || '—'}</td>
                      <td className="td-numeric cell-strong">{fmtEur(t.total)}</td>
                      <td>
                        <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                          <Avatar member={m} size="sm" />
                          <span>{m.name}</span>
                        </div>
                      </td>
                      <td>
                        <span className="chip">
                          <Icon name={t.method === 'telegram' ? 'telegram' : t.method === 'web' ? 'sidebar' : 'edit'} size={11} />
                          {t.method === 'telegram' ? 'Telegram' : t.method === 'web' ? 'Web' : 'Manual'}
                        </span>
                      </td>
                      <td><StatusBadge status={t.status} /></td>
                      <td><Icon name="chevronRight" size={14} className="text-muted" /></td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
            <div className="pagination">
              <span>Mostrando {filtered.length} de {TICKETS.length} tickets</span>
              <div className="pagination-pages">
                <button className="page-btn"><Icon name="chevronLeft" size={12} /></button>
                <button className="page-btn" data-active="true">1</button>
                <button className="page-btn">2</button>
                <button className="page-btn">3</button>
                <button className="page-btn"><Icon name="chevronRight" size={12} /></button>
              </div>
            </div>
          </div>
        </div>
      </div>

      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title="Nuevo gasto manual"
        footer={
          <>
            <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>Cancelar</button>
            <button className="btn btn-primary" onClick={() => setDrawerOpen(false)}>Guardar</button>
          </>
        }
      >
        <div className="field"><label className="label">Importe *</label><input className="input" placeholder="0,00 €" /></div>
        <div className="field"><label className="label">Fecha *</label><input className="input" type="date" defaultValue="2026-05-04" /></div>
        <div className="field"><label className="label">Descripción</label><input className="input" placeholder="Ej: Parking centro" /></div>
        <div className="field"><label className="label">Proveedor</label>
          <select className="select"><option>—</option>{PROVIDERS.map(p => <option key={p.id}>{p.name}</option>)}</select>
        </div>
        <div className="field"><label className="label">Categoría *</label>
          <select className="select">{CATEGORIES.map(c => <option key={c.id}>{c.name}</option>)}</select>
        </div>
        <div className="field"><label className="label">Miembro registrador *</label>
          <select className="select">{MEMBERS.map(m => <option key={m.id}>{m.name}</option>)}</select>
        </div>
      </Drawer>
    </>
  );
};

Object.assign(window, { TicketsPage });
