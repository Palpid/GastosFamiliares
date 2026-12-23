import { useState, useEffect, useCallback } from 'react';
import { NavLink, Outlet, useLocation, useNavigate } from 'react-router-dom';
import { clearRemoteToken, clearToken, getInstanceId, isAuthenticated } from '../api/client';

// ── useTheme hook ────────────────────────────────────────────────────────────
function useTheme() {
  const [theme, setTheme] = useState<'light' | 'dark'>(() => {
    const stored = localStorage.getItem('theme');
    return stored === 'dark' ? 'dark' : 'light';
  });

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  const toggle = useCallback(() => {
    setTheme(prev => {
      const next = prev === 'light' ? 'dark' : 'light';
      localStorage.setItem('theme', next);
      return next;
    });
  }, []);

  return { theme, isDark: theme === 'dark', toggle };
}

// ── Icon paths (lucide-style inline SVGs) ────────────────────────────────────
const ICON_PATHS: Record<string, string> = {
  home: 'M3 9l9-7 9 7v11a2 2 0 0 1-2 2h-4v-8h-6v8H5a2 2 0 0 1-2-2z',
  receipt: 'M4 2v20l3-2 3 2 3-2 3 2 3-2 3 2V2zM8 7h8M8 11h8M8 15h5',
  box: 'M21 8l-9-5-9 5 9 5 9-5zM3 8v8l9 5 9-5V8M12 13v8',
  chart: 'M3 3v18h18M7 14l4-4 4 4 5-5',
  settings: 'M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h0a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h0a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v0a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z',
  chevronRight: 'M9 18l6-6-6-6',
  chevronDown: 'M6 9l6 6 6-6',
  sidebar: 'M3 4h18v16H3zM9 4v16',
  moon: 'M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z',
  sun: 'M12 1v6M12 17v6M4.22 4.22l4.24 4.24M15.54 15.54l4.24 4.24M1 12h6M17 12h6M4.22 19.78l4.24-4.24M15.54 8.46l4.24-4.24M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z',
  logOut: 'M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9',
  bank: 'M3 21h18M3 10h18M5 6l7-3 7 3M4 10v11M20 10v11M8 14v3M12 14v3M16 14v3',
};

function SvgIcon({ name, size = 16, className }: { name: string; size?: number; className?: string }) {
  const d = ICON_PATHS[name];
  if (!d) return null;
  const isMultiPath = d.includes('zM');
  if (isMultiPath) {
    // Split on M after Z to get multiple sub-paths
    const parts = d.split(/(?<=z)M/).map((p, i) =>
      i === 0 ? p : 'M' + p
    );
    return (
      <svg width={size} height={size} viewBox="0 0 24 24" fill="none"
        stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"
        strokeLinejoin="round" className={className}>
        {parts.map((pathD, i) => (
          <path key={i} d={pathD} />
        ))}
      </svg>
    );
  }
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" fill="none"
      stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"
      strokeLinejoin="round" className={className}>
      <path d={d} />
    </svg>
  );
}

// ── Navigation hierarchy ─────────────────────────────────────────────────────
interface NavChild {
  label: string;
  path: string;
}

interface NavGroup {
  id: string;
  label: string;
  icon: string;
  path?: string;       // standalone items (dashboard) navigate directly
  children?: NavChild[];
}

const NAV_GROUPS: NavGroup[] = [
  { id: 'dashboard', label: 'Dashboard', icon: 'home', path: '/dashboard' },
  {
    id: 'tickets', label: 'Tickets', icon: 'receipt',
    children: [
      { label: 'Todos', path: '/tickets' },
      { label: 'Pendientes', path: '/tickets?status=pending' },
      { label: 'Gastos manuales', path: '/tickets?source=manual' },
    ],
  },
  {
    id: 'catalog', label: 'Catálogos', icon: 'box',
    children: [
      { label: 'Genéricos', path: '/catalogs?tab=genericos' },
      { label: 'Categorías', path: '/catalogs?tab=categorias' },
      { label: 'Proveedores', path: '/catalogs?tab=proveedores' },
    ],
  },
  {
    id: 'banks', label: 'Bancos', icon: 'bank',
    children: [
      { label: 'Bancos y cuentas', path: '/banks' },
      { label: 'Revisar importación', path: '/bank-imports' },
    ],
  },
  { id: 'reports', label: 'Informes', icon: 'chart', path: '/reports' },
  {
    id: 'settings', label: 'Configuración', icon: 'settings',
    children: [
      { label: 'Miembros', path: '/settings?tab=miembros' },
      { label: 'Gastos periódicos', path: '/settings?tab=periodicos' },
      { label: 'Telegram bot', path: '/settings?tab=telegram' },
      { label: 'Ajustes generales', path: '/settings?tab=ajustes' },
      { label: 'Copias de seguridad', path: '/settings?tab=backups' },
    ],
  },
];

// ── Sidebar component ────────────────────────────────────────────────────────
function Sidebar({ collapsed, onNavigate }: { collapsed: boolean; onNavigate: () => void }) {
  const location = useLocation();
  const navigate = useNavigate();
  const [expanded, setExpanded] = useState<Record<string, boolean>>({
    tickets: true,
    catalog: false,
    banks: false,
    settings: false,
  });

  const pathname = location.pathname;
  const search = location.search;

  const isChildActive = (childPath: string) => {
    if (childPath.includes('?')) {
      return pathname + search === childPath;
    }
    return pathname === childPath || pathname.startsWith(childPath + '/');
  };

  const isGroupActive = (group: NavGroup) => {
    if (group.path) return pathname === group.path || pathname.startsWith(group.path + '/');
    if (group.children) {
      return group.children.some(c => {
        const basePath = c.path.split('?')[0];
        return pathname === basePath || pathname.startsWith(basePath + '/');
      });
    }
    return false;
  };

  const handleGroupClick = (group: NavGroup) => {
    if (group.children) {
      setExpanded(prev => ({ ...prev, [group.id]: !prev[group.id] }));
      navigate(group.children[0].path);
      onNavigate();
    } else if (group.path) {
      navigate(group.path);
      onNavigate();
    }
  };

  return (
    <aside className="sidebar" data-collapsed={collapsed}>
      <div className="sidebar-brand" onClick={() => { navigate('/dashboard'); onNavigate(); }}>
        <div className="brand-mark">
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none">
            <path d="M3 7l9-5 9 5v10l-9 5-9-5z" stroke="currentColor" strokeWidth="1.6" strokeLinejoin="round" />
            <path d="M8 11h8M8 15h5" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
          </svg>
        </div>
        <div className="sidebar-brand-text">
          <div className="brand-name">Gastos Familiares</div>
        </div>
      </div>

      <nav className="sidebar-nav">
        {NAV_GROUPS.map(group => {
          const active = isGroupActive(group);
          const isExpanded = expanded[group.id];
          return (
            <div key={group.id} className="nav-group">
              <button
                className="nav-item"
                data-active={active && !group.children ? 'true' : undefined}
                data-parent-active={active && !!group.children ? 'true' : undefined}
                onClick={() => handleGroupClick(group)}
              >
                <SvgIcon name={group.icon} size={16} />
                <span className="nav-label">{group.label}</span>
                {group.children && (
                  <SvgIcon
                    name={isExpanded ? 'chevronDown' : 'chevronRight'}
                    size={12}
                    className="nav-caret"
                  />
                )}
              </button>
              {group.children && isExpanded && (
                <div className="nav-children">
                  {group.children.map(child => (
                    <NavLink
                      key={child.path}
                      to={child.path}
                      className="nav-child"
                      data-active={isChildActive(child.path) ? 'true' : undefined}
                      onClick={onNavigate}
                    >
                      <span>{child.label}</span>
                    </NavLink>
                  ))}
                </div>
              )}
            </div>
          );
        })}
      </nav>

      {isAuthenticated() && (
        <div className="sidebar-footer">
          <div className="footer-user">
            <div className="sidebar-avatar">U</div>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div className="sidebar-user-name" style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>Usuario</div>
              <div className="sidebar-user-role">Admin</div>
            </div>
          </div>
        </div>
      )}
    </aside>
  );
}

// ── Layout component ─────────────────────────────────────────────────────────
export function Layout() {
  const navigate = useNavigate();
  const { isDark, toggle } = useTheme();
  const [collapsed, setCollapsed] = useState(false);

  // T03/051: on mobile the toggle opens the sidebar as a drawer overlay (see the
  // sidebar-backdrop comment below / styles.css's `@media (max-width: 640px)` block). Navigating
  // while the drawer was open left it open over the newly-navigated page — confirmed real
  // capture: tapping "Configuración" from the open drawer at 375px kept the drawer covering
  // Settings instead of closing. `Sidebar` calls this straight from its own nav click handlers
  // (not a location-change effect — that pattern trips `react-hooks/set-state-in-effect`, and
  // every other place in this file that needs the mobile breakpoint already reads it the same
  // way at click-time, e.g. `handleGroupClick` in `Sidebar` below). Only matters at the mobile
  // breakpoint — at tablet/desktop widths `collapsed` instead means "icon-only sidebar", a
  // persistent user preference that must survive navigation, not something to reset here.
  const closeMobileDrawer = useCallback(() => {
    if (window.matchMedia('(max-width: 640px)').matches) {
      setCollapsed(false);
    }
  }, []);

  const handleLogout = () => {
    const instanceId = getInstanceId();
    if (instanceId) {
      clearRemoteToken(instanceId);
    } else {
      clearToken();
    }
    navigate('/login');
  };

  return (
    <div className="app-shell" data-collapsed={collapsed}>
      <Sidebar collapsed={collapsed} onNavigate={closeMobileDrawer} />
      {/* T03: on mobile the toggle opens the sidebar as an off-canvas overlay (styles.css);
          this backdrop closes it on outside click. Inert at tablet/desktop widths. */}
      <div className="sidebar-backdrop" onClick={() => setCollapsed(false)} />
      <main className="main">
        <div className="topbar">
          <button
            className="btn btn-ghost btn-icon"
            onClick={() => setCollapsed(c => !c)}
            title="Colapsar sidebar"
            aria-label="Colapsar sidebar"
          >
            <SvgIcon name="sidebar" size={16} />
          </button>
          <div style={{ flex: 1 }} />
          {isAuthenticated() && (
            <button
              className="btn btn-ghost btn-icon"
              onClick={toggle}
              title={isDark ? 'Modo claro' : 'Modo oscuro'}
              aria-label={isDark ? 'Modo claro' : 'Modo oscuro'}
            >
              <SvgIcon name={isDark ? 'sun' : 'moon'} size={16} />
            </button>
          )}
          {isAuthenticated() && (
            <button
              className="btn btn-ghost btn-icon"
              onClick={handleLogout}
              title="Cerrar sesión"
              aria-label="Cerrar sesión"
            >
              <SvgIcon name="logOut" size={16} />
            </button>
          )}
        </div>
        <Outlet />
      </main>
    </div>
  );
}
