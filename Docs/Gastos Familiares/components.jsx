// === Icons (lucide-style inline SVGs) ===
const Icon = ({ name, size = 16, ...rest }) => {
  const paths = {
    home: 'M3 9l9-7 9 7v11a2 2 0 0 1-2 2h-4v-8h-6v8H5a2 2 0 0 1-2-2z',
    receipt: 'M4 2v20l3-2 3 2 3-2 3 2 3-2 3 2V2zM8 7h8M8 11h8M8 15h5',
    folder: 'M4 4h6l2 2h8a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z',
    box: 'M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8',
    chart: 'M3 3v18h18M7 14l4-4 4 4 5-5',
    settings: 'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h0a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h0a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v0a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z',
    chevronLeft: 'M15 18l-6-6 6-6',
    chevronRight: 'M9 18l6-6-6-6',
    chevronDown: 'M6 9l6 6 6-6',
    chevronUp: 'M18 15l-6-6-6 6',
    sidebar: 'M3 4h18v16H3zM9 4v16',
    plus: 'M12 5v14M5 12h14',
    x: 'M18 6L6 18M6 6l12 12',
    check: 'M20 6L9 17l-5-5',
    edit: 'M11 4H4a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7M18.5 2.5a2.121 2.121 0 0 1 3 3L12 15l-4 1 1-4 9.5-9.5z',
    trash: 'M3 6h18M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2',
    search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM21 21l-4.35-4.35',
    filter: 'M22 3H2l8 9.46V19l4 2v-8.54z',
    download: 'M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3',
    eye: 'M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z',
    eyeOff: 'M17.94 17.94A10.06 10.06 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19m-6.72-1.07a3 3 0 1 1-4.24-4.24M1 1l22 22',
    arrowUp: 'M12 19V5M5 12l7-7 7 7',
    arrowDown: 'M12 5v14M19 12l-7 7-7-7',
    arrowRight: 'M5 12h14M12 5l7 7-7 7',
    grip: 'M9 6h.01M9 12h.01M9 18h.01M15 6h.01M15 12h.01M15 18h.01',
    sun: 'M12 1v6M12 17v6M4.22 4.22l4.24 4.24M15.54 15.54l4.24 4.24M1 12h6M17 12h6M4.22 19.78l4.24-4.24M15.54 8.46l4.24-4.24M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z',
    moon: 'M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z',
    bell: 'M18 8a6 6 0 0 0-12 0c0 7-3 9-3 9h18s-3-2-3-9M13.73 21a2 2 0 0 1-3.46 0',
    image: 'M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM8.5 11a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM21 15l-5-5-9 9',
    telegram: 'M22 2L11 13M22 2l-7 20-4-9-9-4z',
    user: 'M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z',
    users: 'M17 21v-2a4 4 0 0 0-4-4H5a4 4 0 0 0-4 4v2M9 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM23 21v-2a4 4 0 0 0-3-3.87M16 3.13a4 4 0 0 1 0 7.75',
    mail: 'M2 4h20v16H2zM22 6l-10 7L2 6',
    info: 'M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zM12 16v-4M12 8h.01',
    alert: 'M10.29 3.86L1.82 18a2 2 0 0 0 1.71 3h16.94a2 2 0 0 0 1.71-3L13.71 3.86a2 2 0 0 0-3.42 0zM12 9v4M12 17h.01',
    sparkles: 'M12 2v6M12 16v6M2 12h6M16 12h6M5 5l4 4M15 15l4 4M19 5l-4 4M9 15l-4 4',
    refresh: 'M23 4v6h-6M1 20v-6h6M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15',
    shoppingCart: 'M9 22a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM20 22a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM1 1h4l2.68 13.39a2 2 0 0 0 2 1.61h9.72a2 2 0 0 0 2-1.61L23 6H6',
    coffee: 'M18 8h1a4 4 0 1 1 0 8h-1M2 8h16v9a4 4 0 0 1-4 4H6a4 4 0 0 1-4-4zM6 1v3M10 1v3M14 1v3',
    calendar: 'M19 4H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2zM16 2v4M8 2v4M3 10h18',
    moreVertical: 'M12 13a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM12 6a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM12 20a1 1 0 1 0 0-2 1 1 0 0 0 0 2z',
    pieChart: 'M21.21 15.89A10 10 0 1 1 8 2.83M22 12A10 10 0 0 0 12 2v10z',
    barChart: 'M12 20V10M18 20V4M6 20v-6',
    trendingUp: 'M23 6l-9.5 9.5-5-5L1 18M17 6h6v6',
    fileText: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8zM14 2v6h6M16 13H8M16 17H8M10 9H8',
    package: 'M16.5 9.4l-9-5.19M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16zM3.27 6.96L12 12.01l8.73-5.05M12 22.08V12',
    tag: 'M20.59 13.41l-7.17 7.17a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82zM7 7h.01',
    mapPin: 'M21 10c0 7-9 13-9 13s-9-6-9-13a9 9 0 0 1 18 0zM12 7a3 3 0 1 0 0 6 3 3 0 0 0 0-6z',
    fileImage: 'M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M10 12a1 1 0 1 0 0-2 1 1 0 0 0 0 2z M20 17l-3-3-7 7',
    signal: 'M2 20h.01M7 20v-4M12 20V10M17 20V4',
    wifi: 'M5 12.55a11 11 0 0 1 14.08 0M1.42 9a16 16 0 0 1 21.16 0M8.53 16.11a6 6 0 0 1 6.95 0M12 20h.01',
    mic: 'M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3zM19 10v2a7 7 0 0 1-14 0v-2M12 19v4M8 23h8',
  };
  return (
    <svg xmlns="http://www.w3.org/2000/svg" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" {...rest}>
      <path d={paths[name] || paths.info} />
    </svg>
  );
};

// === Avatar ===
const Avatar = ({ member, size = '' }) => (
  <div className={`member-avatar ${size ? 'size-' + size : ''}`} style={{ background: member.color }}>
    {member.short}
  </div>
);

// === Status Badge ===
const StatusBadge = ({ status }) => (
  <span className={`badge ${statusBadgeClass(status)}`}>
    <span className="badge-dot"></span>
    {statusLabel(status)}
  </span>
);

// === Period Picker ===
const PeriodPicker = ({ month, year, onPrev, onNext }) => {
  const monthNames = ['Enero','Febrero','Marzo','Abril','Mayo','Junio','Julio','Agosto','Septiembre','Octubre','Noviembre','Diciembre'];
  return (
    <div className="period-picker">
      <button onClick={onPrev}><Icon name="chevronLeft" /></button>
      <span className="period-label">{monthNames[month]} {year}</span>
      <button onClick={onNext}><Icon name="chevronRight" /></button>
    </div>
  );
};

// === Sidebar (legacy — unused, kept for reference) ===
const SidebarLegacy = ({ collapsed, onToggleCollapsed, route, onNavigate, openGroups, onToggleGroup }) => {
  const groups = [
    {
      id: 'main',
      items: [
        { id: 'dashboard', label: 'Dashboard', icon: 'home' },
      ],
    },
    {
      id: 'tickets',
      label: 'Tickets',
      icon: 'receipt',
      badge: 3,
      items: [
        { id: 'tickets', label: 'Todos los tickets' },
        { id: 'tickets-pending', label: 'Pendientes', badge: 3 },
        { id: 'tickets-manual', label: 'Gastos manuales' },
      ],
    },
    {
      id: 'catalog',
      label: 'Catálogos',
      icon: 'box',
      items: [
        { id: 'items', label: 'Artículos genéricos' },
        { id: 'categories', label: 'Categorías' },
        { id: 'providers', label: 'Proveedores' },
      ],
    },
    {
      id: 'reports',
      label: 'Informes',
      icon: 'chart',
      items: [
        { id: 'report-aportacion', label: 'Aportación / Gasto' },
        { id: 'report-esfuerzo', label: 'Esfuerzo económico' },
        { id: 'report-evolucion', label: 'Evolución temporal' },
        { id: 'report-top-products', label: 'Top productos' },
        { id: 'report-top-categories', label: 'Top categorías' },
        { id: 'report-consumo', label: 'Consumo artículo' },
      ],
    },
    {
      id: 'config',
      label: 'Configuración',
      icon: 'settings',
      items: [
        { id: 'members', label: 'Miembros' },
        { id: 'periodic', label: 'Gastos periódicos' },
        { id: 'telegram', label: 'Telegram' },
        { id: 'settings', label: 'Ajustes generales' },
      ],
    },
  ];

  return (
    <aside className="sidebar">
      <div className="sidebar-header">
        <div className="sidebar-logo">€</div>
        {!collapsed && <div className="sidebar-title">Gastos Familiares</div>}
        <button className="sidebar-collapse-btn" onClick={onToggleCollapsed} aria-label="Toggle sidebar">
          <Icon name="sidebar" size={14} />
        </button>
      </div>
      <nav className="sidebar-nav">
        {groups.map((g, gi) => {
          if (g.id === 'main') {
            return g.items.map(it => (
              <button
                key={it.id}
                className="sidebar-item"
                data-active={route === it.id}
                onClick={() => onNavigate(it.id)}
              >
                <Icon name={it.icon} className="sidebar-item-icon" />
                <span className="sidebar-item-label">{it.label}</span>
              </button>
            ));
          }
          const isOpen = openGroups[g.id] !== false;
          const isGroupActive = g.items.some(i => i.id === route);
          return (
            <div key={g.id}>
              <button
                className="sidebar-group-label"
                data-collapsed={!isOpen}
                onClick={() => onToggleGroup(g.id)}
              >
                <Icon name={g.icon} size={13} />
                <span>{g.label}</span>
                {g.badge && !collapsed && <span className="sidebar-item-badge">{g.badge}</span>}
                {!collapsed && <Icon name="chevronDown" size={12} className="chev" />}
              </button>
              {(isOpen || collapsed) && g.items.map(it => (
                <button
                  key={it.id}
                  className={`sidebar-item ${collapsed ? '' : 'sidebar-sub'}`}
                  data-active={route === it.id}
                  onClick={() => onNavigate(it.id)}
                >
                  {collapsed && <Icon name={g.icon} className="sidebar-item-icon" />}
                  <span className="sidebar-item-label">{it.label}</span>
                  {it.badge && <span className="sidebar-item-badge">{it.badge}</span>}
                </button>
              ))}
            </div>
          );
        })}
      </nav>
      <div className="sidebar-footer">
        <div className="sidebar-avatar">D</div>
        {!collapsed && (
          <div>
            <div className="sidebar-user-name">David</div>
            <div className="sidebar-user-role">Administrador</div>
          </div>
        )}
      </div>
    </aside>
  );
};

// === Page Header ===
const PageHeader = ({ breadcrumb, title, actions, onNavigate }) => (
  <header className="page-header">
    <div style={{ flex: 1, minWidth: 0 }}>
      {breadcrumb && (
        <div className="breadcrumb">
          {breadcrumb.map((b, i) => (
            <React.Fragment key={i}>
              {i > 0 && <span className="breadcrumb-sep">/</span>}
              {b.route ? (
                <a className="breadcrumb-item" onClick={() => onNavigate && onNavigate(b.route)} style={{ cursor: 'pointer' }}>{b.label}</a>
              ) : (
                <span className={i === breadcrumb.length - 1 ? 'breadcrumb-current' : 'breadcrumb-item'}>{b.label}</span>
              )}
            </React.Fragment>
          ))}
        </div>
      )}
      {title && <h1 className="page-title" style={{ marginTop: 4 }}>{title}</h1>}
    </div>
    {actions && <div className="flex gap-2 items-center">{actions}</div>}
  </header>
);

// === Toast (simple) ===
const Toast = ({ message, type = 'success', onClose }) => (
  <div style={{
    position: 'fixed', bottom: 20, right: 20, zIndex: 300,
    background: type === 'success' ? 'var(--ok)' : 'var(--danger)',
    color: 'white', padding: '12px 18px', borderRadius: 'var(--r-md)',
    boxShadow: 'var(--shadow-lg)', fontSize: 13, fontWeight: 500,
    display: 'flex', alignItems: 'center', gap: 10,
  }}>
    <Icon name={type === 'success' ? 'check' : 'alert'} size={16} />
    {message}
    <button onClick={onClose} style={{ color: 'white', marginLeft: 8 }}><Icon name="x" size={14} /></button>
  </div>
);

// === Drawer ===
const Drawer = ({ open, onClose, title, wide, children, footer }) => (
  <>
    <div className="drawer-overlay" data-open={open} onClick={onClose} />
    <div className="drawer" data-open={open} data-wide={wide}>
      <div className="drawer-header">
        <h2 className="drawer-title">{title}</h2>
        <button className="btn btn-ghost btn-icon btn-sm" onClick={onClose}><Icon name="x" /></button>
      </div>
      <div className="drawer-body">{children}</div>
      {footer && <div className="drawer-footer">{footer}</div>}
    </div>
  </>
);

Object.assign(window, {
  Icon, Avatar, StatusBadge, PeriodPicker, Sidebar, PageHeader, Toast, Drawer,
});
