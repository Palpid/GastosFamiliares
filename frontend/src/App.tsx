import { lazy, Suspense, Component, type ReactNode } from 'react';
import { BrowserRouter, Routes, Route, Navigate } from 'react-router-dom';
import { Toaster } from 'react-hot-toast';
import { Layout } from './components/Layout';
import { LandingPage } from './pages/LandingPage';
import { getInstanceId, isAuthenticated } from './api/client';

// T09/051 (Core Web Vitals): route-level code-splitting. `LandingPage` above stays a static
// import on purpose — it's the public, no-login entry point (specs/033 US2/FR-006/FR-008,
// specs/052) and must ship in the smallest possible initial chunk, never deferred behind its
// own Suspense boundary. Every authenticated-app page/report below was previously a static
// top-level import, so an anonymous landing visitor downloaded the entire ~1MB app bundle
// (Dashboard, Settings, Reports, bank imports, ...) for nothing. `React.lazy` + `Suspense` here
// gives each route its own chunk, following the same dynamic-`import()` pattern already proven
// in this build by `api/client.ts`'s `secureChannel` module.
const LoginPage = lazy(() => import('./pages/LoginPage').then((m) => ({ default: m.LoginPage })));
const McpLinkPage = lazy(() => import('./pages/McpLinkPage').then((m) => ({ default: m.McpLinkPage })));
const TicketsPage = lazy(() => import('./pages/TicketsPage').then((m) => ({ default: m.TicketsPage })));
const TicketDetailPage = lazy(() => import('./pages/TicketDetailPage').then((m) => ({ default: m.TicketDetailPage })));
const CatalogsPage = lazy(() => import('./pages/CatalogsPage').then((m) => ({ default: m.CatalogsPage })));
const BanksPage = lazy(() => import('./pages/BanksPage').then((m) => ({ default: m.BanksPage })));
const BankImportsPage = lazy(() => import('./pages/BankImportsPage').then((m) => ({ default: m.BankImportsPage })));
const BankStatementReviewPage = lazy(() =>
  import('./pages/BankStatementReviewPage').then((m) => ({ default: m.BankStatementReviewPage }))
);
const SettingsPage = lazy(() => import('./pages/SettingsPage').then((m) => ({ default: m.SettingsPage })));
const DashboardPage = lazy(() => import('./pages/DashboardPage'));
const ReportsPage = lazy(() => import('./pages/ReportsPage'));
const ReportDetailPage = lazy(() => import('./pages/ReportDetailPage'));
const RecurringExpensesView = lazy(() => import('./reports/RecurringExpensesView'));
const PriceEvolutionReport = lazy(() => import('./reports/PriceEvolutionReport'));
const SpendDecompositionReport = lazy(() => import('./reports/SpendDecompositionReport'));
const PersonalIpcReport = lazy(() => import('./reports/PersonalIpcReport'));
const EstablishmentPriceComparisonReport = lazy(() => import('./reports/EstablishmentPriceComparisonReport'));

function ProtectedRoute({ children }: { children: React.ReactNode }) {
  if (!isAuthenticated()) {
    return <Navigate to="/login" replace />;
  }
  return <>{children}</>;
}

// T09/051: reuses the existing `.report-loading` visual pattern (already used by every report
// view, see `reports/ReportLayout.tsx` and siblings) instead of inventing a new loading style.
// It only shows briefly while a route chunk is fetched.
function RouteLoadingFallback() {
  return <div className="report-loading">Cargando...</div>;
}

// T11/051: T09's route-level code-splitting (the `React.lazy` + `Suspense` block above)
// had no `ErrorBoundary` anywhere around it. Repro: load the app, go offline, click a
// sidebar link to a not-yet-fetched route chunk → `Failed to fetch dynamically imported
// module` throws during the lazy import, nothing catches it, and the whole app (sidebar,
// topbar, everything) unmounts to a blank page — the classic React.lazy-without-boundary
// failure mode (also hits real users after a deploy rotates chunk hashes while they have
// a stale tab open). A function component can't implement `componentDidCatch`/
// `getDerivedStateFromError`, so this one genuinely has to be a class. Kept intentionally
// minimal (one error message + a reload button) — this doesn't need to distinguish
// offline/stale-chunk/other-render-error, a full reload re-fetches `index.html` and gets
// fresh chunk references either way.
class RouteErrorBoundary extends Component<{ children: ReactNode }, { hasError: boolean }> {
  state = { hasError: false };

  static getDerivedStateFromError() {
    return { hasError: true };
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="report-loading" style={{ flexDirection: 'column', gap: 12 }}>
          <span>No se pudo cargar esta página.</span>
          <button className="btn btn-secondary" onClick={() => window.location.reload()}>
            Recargar
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

export default function App() {
  // Modo remoto (specs/017-remote-local-agent): la app se sirve bajo `/<InstanceId>/...`. Fijar
  // `basename` es lo único que hace falta para que TODAS las rutas de abajo (`/login`,
  // `/dashboard`, `/tickets`, ...) y todo `navigate()`/`<Link>` absoluto sigan funcionando sin
  // cambios — React Router los resuelve relativos al basename automáticamente.
  const instanceId = getInstanceId();
  const basename = instanceId ? `/${instanceId}` : undefined;

  // specs/033-agent-release-distribution (US2, FR-006/FR-008) + specs/052: la landing forma parte
  // del control-plane (`mcp-gateway`) en cualquier build — la raíz sin InstanceId es siempre
  // pública (todavía no hay dataplane vinculado a esta URL) y no tiene sentido como login, así
  // que se muestra la landing con la opción de descargar el agente y suscribirse. `getInstanceId`
  // ya es puramente runtime (regex sobre la URL, ver `api/client.ts`), por eso esta condición no
  // depende de ninguna variable de build.
  if (!instanceId) {
    return <LandingPage />;
  }

  return (
    <BrowserRouter basename={basename}>
      <Toaster position="top-right" />
      <RouteErrorBoundary>
      <Suspense fallback={<RouteLoadingFallback />}>
        <Routes>
          <Route path="/login" element={<LoginPage />} />
          {/* specs/037-agent-mcp-server (T017): igual que /login, fuera de ProtectedRoute — no
              exige sesión local, la identidad la aporta Keycloak (contracts/account-linking-page.md). */}
          <Route path="/mcp/link" element={<McpLinkPage />} />
          <Route path="/" element={<ProtectedRoute><Layout /></ProtectedRoute>}>
            <Route index element={<Navigate to="/dashboard" replace />} />
            <Route path="dashboard" element={<DashboardPage />} />
            <Route path="reports" element={<ReportsPage />} />
            <Route path="reports/recurring" element={<RecurringExpensesView />} />
            <Route path="reports/price-evolution" element={<PriceEvolutionReport />} />
            <Route path="reports/spend-decomposition" element={<SpendDecompositionReport />} />
            <Route path="reports/personal-ipc" element={<PersonalIpcReport />} />
            <Route path="reports/establishment-comparison" element={<EstablishmentPriceComparisonReport />} />
            <Route path="reports/:type" element={<ReportDetailPage />} />
            <Route path="tickets" element={<TicketsPage />} />
            <Route path="tickets/:id" element={<TicketDetailPage />} />
            <Route path="categories" element={<Navigate to="/catalogs" replace />} />
            <Route path="providers" element={<Navigate to="/catalogs" replace />} />
            <Route path="articles" element={<Navigate to="/catalogs" replace />} />
            <Route path="catalogs" element={<CatalogsPage />} />
            <Route path="banks" element={<BanksPage />} />
            <Route path="bank-imports" element={<BankImportsPage />} />
            <Route path="bank-imports/:importId/review" element={<BankStatementReviewPage />} />
            <Route path="settings" element={<SettingsPage />} />
            <Route path="members" element={<Navigate to="/settings" replace />} />
            <Route path="periodic-expenses" element={<Navigate to="/settings" replace />} />
          </Route>
        </Routes>
      </Suspense>
      </RouteErrorBoundary>
    </BrowserRouter>
  );
}
