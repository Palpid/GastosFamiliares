// === Sidebar + Layout + Router ===
// (cache-bust marker)
const NAV_ITEMS = [
  { id: 'dashboard', label: 'Dashboard', icon: 'home' },
  {
    id: 'tickets', label: 'Tickets', icon: 'receipt',
    children: [
      { id: 'tickets', label: 'Todos los tickets' },
      { id: 'tickets-pending', label: 'Pendientes', badge: () => TICKETS.filter(t => t.status === 'pending' || t.status === 'duplicate' || t.status === 'rejected').length },
      { id: 'tickets-manual', label: 'Gastos manuales' },
    ],
  },
  {
    id: 'catalog', label: 'Catálogos', icon: 'box',
    children: [
      { id: 'catalog-articulos', label: 'Artículos' },
      { id: 'catalog-genericos', label: 'Genéricos' },
      { id: 'catalog-categorias', label: 'Categorías' },
      { id: 'catalog-proveedores', label: 'Proveedores' },
    ],
  },
  {
    id: 'reports', label: 'Informes', icon: 'chart',
    children: [
      { id: 'reports-gasto-categoria', label: 'Por categoría' },
      { id: 'reports-gasto-proveedor', label: 'Por proveedor' },
      { id: 'reports-evolucion', label: 'Evolución temporal' },
      { id: 'reports-productos', label: 'Top productos' },
      { id: 'reports-precios', label: 'Histórico precios' },
      { id: 'reports-miembros', label: 'Por miembro' },
    ],
  },
  {
    id: 'settings', label: 'Configuración', icon: 'settings',
    children: [
      { id: 'settings-miembros', label: 'Miembros' },
      { id: 'settings-periodicos', label: 'Gastos periódicos' },
      { id: 'settings-telegram', label: 'Telegram bot' },
      { id: 'settings-banco', label: 'Importación bancaria' },
      { id: 'settings-ajustes', label: 'Ajustes generales' },
    ],
  },
];

const Sidebar = ({ route, onNavigate, collapsed }) => {
  const [expanded, setExpanded] = React.useState({ tickets: true, catalog: false, reports: false, settings: false });
  const isActive = (id) => route === id || route.startsWith(id + '-') || route.startsWith(id + '/');
  const isParentActive = (item) => isActive(item.id) || (item.children || []).some(c => route === c.id);

  return (
    <aside className="sidebar" data-collapsed={collapsed}>
      <div className="sidebar-brand" onClick={() => onNavigate('dashboard')}>
        <div className="brand-mark">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
            <path d="M3 7l9-5 9 5v10l-9 5-9-5z" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round"/>
            <path d="M8 11h8M8 15h5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"/>
          </svg>
        </div>
        {!collapsed && (
          <div>
            <div className="brand-name">Gastos Familiares</div>
            <div className="brand-sub">Familia García-Pérez</div>
          </div>
        )}
      </div>

      <nav className="sidebar-nav">
        {NAV_ITEMS.map(item => {
          const active = isParentActive(item);
          const isExpanded = expanded[item.id];
          return (
            <div key={item.id} className="nav-group">
              <button
                className="nav-item"
                data-active={active && !item.children}
                data-parent-active={active && item.children ? 'true' : undefined}
                onClick={() => {
                  if (item.children) {
                    setExpanded({ ...expanded, [item.id]: !isExpanded });
                    onNavigate(item.children[0].id);
                  } else {
                    onNavigate(item.id);
                  }
                }}
              >
                <Icon name={item.icon} size={16} />
                {!collapsed && <span className="nav-label">{item.label}</span>}
                {!collapsed && item.children && (
                  <Icon name={isExpanded ? 'chevronDown' : 'chevronRight'} size={12} className="nav-caret" />
                )}
              </button>
              {!collapsed && item.children && isExpanded && (
                <div className="nav-children">
                  {item.children.map(c => (
                    <button
                      key={c.id}
                      className="nav-child"
                      data-active={route === c.id || route.startsWith(c.id + '/')}
                      onClick={() => onNavigate(c.id)}
                    >
                      <span>{c.label}</span>
                      {c.badge && c.badge() > 0 && <span className="nav-badge">{c.badge()}</span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </nav>

      {!collapsed && (
        <div className="sidebar-footer">
          <div className="footer-user">
            <Avatar member={MEMBERS[0]} size="md" />
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="font-medium text-sm" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>{MEMBERS[0].name}</div>
              <div className="text-muted text-xs">Admin</div>
            </div>
            <button className="btn btn-ghost btn-icon btn-sm"><Icon name="moreVertical" size={14} /></button>
          </div>
        </div>
      )}
    </aside>
  );
};

// === Main App ===
const TWEAK_DEFAULTS = /*EDITMODE-BEGIN*/{
  "primaryColor": "#c8896a",
  "density": "regular",
  "dark": false,
  "fontSize": 14
}/*EDITMODE-END*/;

const App = () => {
  const [route, setRoute] = React.useState(() => window.location.hash.slice(1) || 'dashboard');
  const [collapsed, setCollapsed] = React.useState(false);
  const [t, setTweak] = useTweaks(TWEAK_DEFAULTS);

  React.useEffect(() => {
    const onHash = () => setRoute(window.location.hash.slice(1) || 'dashboard');
    window.addEventListener('hashchange', onHash);
    return () => window.removeEventListener('hashchange', onHash);
  }, []);

  const navigate = (r) => {
    window.location.hash = r;
    setRoute(r);
    window.scrollTo(0, 0);
  };

  // Apply tweaks
  React.useEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = t.dark ? 'dark' : 'light';
    root.dataset.density = t.density;
    root.style.setProperty('--accent', t.primaryColor);
    root.style.setProperty('--accent-soft', hexToSoft(t.primaryColor));
    root.style.setProperty('--base-font', `${t.fontSize}px`);
  }, [t]);

  // Page routing
  let page;
  if (route === 'dashboard') page = <Dashboard onNavigate={navigate} />;
  else if (route === 'tickets') page = <TicketsPage variant="all" onNavigate={navigate} />;
  else if (route === 'tickets-pending') page = <TicketsPage variant="pending" onNavigate={navigate} />;
  else if (route === 'tickets-manual') page = <TicketsPage variant="manual" onNavigate={navigate} />;
  else if (route.startsWith('ticket/')) page = <TicketDetail ticketId={route.split('/')[1]} onNavigate={navigate} />;
  else if (route.startsWith('catalog-')) page = <CatalogPage subview={route.replace('catalog-', '')} onNavigate={navigate} />;
  else if (route.startsWith('reports-')) page = <ReportsPage subview={route.replace('reports-', '')} onNavigate={navigate} />;
  else if (route.startsWith('settings-')) page = <SettingsPage subview={route.replace('settings-', '')} onNavigate={navigate} />;
  else page = <Dashboard onNavigate={navigate} />;

  return (
    <div className="app-shell">
      <Sidebar route={route} onNavigate={navigate} collapsed={collapsed} />
      <main className="main">
        <div className="topbar">
          <button className="btn btn-ghost btn-icon" onClick={() => setCollapsed(!collapsed)}>
            <Icon name="sidebar" size={16} />
          </button>
          <div className="search-bar">
            <Icon name="search" size={14} className="text-muted" />
            <input placeholder="Buscar tickets, productos, proveedores..." />
            <span className="kbd">⌘K</span>
          </div>
          <button className="btn btn-ghost btn-icon" title="Notificaciones"><Icon name="bell" size={16} /></button>
          <button className="btn btn-ghost btn-icon" onClick={() => setTweak('dark', !t.dark)} title="Tema">
            <Icon name={t.dark ? 'sun' : 'moon'} size={16} />
          </button>
          <Avatar member={MEMBERS[0]} size="md" />
        </div>
        {page}
      </main>

      <TweaksPanel>
        <TweakSection label="Tema" />
        <TweakColor label="Color principal" value={t.primaryColor} onChange={(v) => setTweak('primaryColor', v)} />
        <TweakToggle label="Modo oscuro" value={t.dark} onChange={(v) => setTweak('dark', v)} />
        <TweakSection label="Densidad" />
        <TweakRadio label="Espaciado" value={t.density} options={['compact', 'regular', 'comfy']} onChange={(v) => setTweak('density', v)} />
        <TweakSection label="Tipografía" />
        <TweakSlider label="Tamaño base" value={t.fontSize} min={12} max={18} unit="px" onChange={(v) => setTweak('fontSize', v)} />
      </TweaksPanel>
    </div>
  );
};

const hexToSoft = (hex) => {
  // simple alpha-blend approximation: return rgba with low alpha
  const r = parseInt(hex.slice(1, 3), 16);
  const g = parseInt(hex.slice(3, 5), 16);
  const b = parseInt(hex.slice(5, 7), 16);
  return `rgba(${r}, ${g}, ${b}, 0.12)`;
};

Object.assign(window, { Sidebar, App });
ReactDOM.createRoot(document.getElementById('root')).render(<App />);
