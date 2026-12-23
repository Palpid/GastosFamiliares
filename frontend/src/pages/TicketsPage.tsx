import { useState, useEffect, useCallback, useMemo } from 'react';
import { useNavigate, useLocation } from 'react-router-dom';
import {
  tickets as ticketApi,
  members as memberApi,
  categories as categoryApi,
  providers as providerApi,
} from '../api/client';
import type {
  TicketResponse,
  ValidationStatus,
  EntryMethod,
  TicketType,
  CreateManualExpenseRequest,
  MemberResponse,
  CategoryResponse,
  ProviderResponse,
} from '../api/types';
import { Drawer } from '../components/Drawer';
import PageHeader from '../components/PageHeader';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import StatusBadge from '../components/StatusBadge';
import Avatar from '../components/Avatar';
import { getMemberColor } from '../utils/colors';
import toast from 'react-hot-toast';

// ── Helpers ────────────────────────────────────────────────────

function formatCurrency(value: number): string {
  return new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'EUR' }).format(value);
}

// Normaliza "YYYY-MM-DD" (fecha sin hora), ISO 8601 ("...T...") y el formato
// espaciado de SQLite CURRENT_TIMESTAMP ("YYYY-MM-DD HH:MM:SS") a un string que
// Date() siempre interpreta correctamente.
function normalizeTimestamp(value: string): string {
  if (value.includes('T')) return value;
  if (value.includes(':')) return value.replace(' ', 'T');
  return `${value}T00:00:00`;
}

function formatDate(dateStr: string): string {
  if (!dateStr) return '—';
  const [y, m, d] = normalizeTimestamp(dateStr).split('T')[0].split('-');
  return `${d}/${m}/${y}`;
}

function formatTime(dateStr: string): string {
  if (!dateStr) return '';
  // receivedDate puede venir en ISO 8601 o en el formato espaciado de SQLite
  try {
    const dt = new Date(normalizeTimestamp(dateStr));
    return dt.toLocaleTimeString('es-ES', { hour: '2-digit', minute: '2-digit' });
  } catch {
    return '';
  }
}

function todayString(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

function getEntryMethodIcon(method: EntryMethod): string {
  switch (method) {
    case 'Telegram': return 'telegram';
    case 'Web': return 'sidebar';
    case 'Manual': return 'edit';
    default: return 'edit';
  }
}

function getEntryMethodLabel(method: EntryMethod): string {
  switch (method) {
    case 'Telegram': return 'Telegram';
    case 'Web': return 'Web';
    case 'Manual': return 'Manual';
    case 'BankStatement': return 'Extracto bancario';
    default: return method;
  }
}

function formatSignedAmount(total: number, type: TicketType): string {
  const sign = type === 'Ingreso' ? '+' : '-';
  return `${sign}${formatCurrency(Math.abs(total))}`;
}

// ── Variant from URL ───────────────────────────────────────────

type Variant = 'all' | 'pending' | 'manual';

function useVariant(): Variant {
  const location = useLocation();
  const params = new URLSearchParams(location.search);
  if (params.get('status') === 'pending') return 'pending';
  if (params.get('source') === 'manual') return 'manual';
  return 'all';
}

// ── Pagination state ───────────────────────────────────────────

const PAGE_SIZE = 20;

// ── Main Page ──────────────────────────────────────────────────

export function TicketsPage() {
  const navigate = useNavigate();
  const variant = useVariant();

  // Data
  const [data, setData] = useState<TicketResponse[]>([]);
  const [allMembers, setAllMembers] = useState<MemberResponse[]>([]);
  const [allCategories, setAllCategories] = useState<CategoryResponse[]>([]);
  const [allProviders, setAllProviders] = useState<ProviderResponse[]>([]);
  const [loading, setLoading] = useState(true);

  // Filter sidebar
  const [filtersCollapsed, setFiltersCollapsed] = useState(false);
  const [search, setSearch] = useState('');
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');
  const [filterProviderId, setFilterProviderId] = useState<number | ''>('');
  const [filterCategoryId, setFilterCategoryId] = useState<number | ''>('');
  const [filterMemberId, setFilterMemberId] = useState<number | ''>('');
  const [statusFilter, setStatusFilter] = useState<ValidationStatus[]>([]);

  // Pagination
  const [page, setPage] = useState(1);

  // Manual expense drawer
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [saving, setSaving] = useState(false);

  // Manual expense form state
  const [formDate, setFormDate] = useState(todayString());
  const [formDescription, setFormDescription] = useState('');
  const [formTotal, setFormTotal] = useState('');
  const [formMemberId, setFormMemberId] = useState<number | ''>('');
  const [formCategoryId, setFormCategoryId] = useState<number | ''>('');
  const [formProviderId, setFormProviderId] = useState<number | ''>('');

  // ── Data fetching ──────────────────────────────────────────

  const fetchTickets = useCallback(async () => {
    try {
      const result = await ticketApi.getAll({});
      setData(result);
    } catch {
      toast.error('Error al cargar tickets');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    fetchTickets();
  }, [fetchTickets]);

  useEffect(() => {
    memberApi.getAll().then(setAllMembers).catch(() => {});
    categoryApi.getAll().then(setAllCategories).catch(() => {});
    providerApi.getAll().then(setAllProviders).catch(() => {});
  }, []);

  // ── Member lookup ──────────────────────────────────────────

  const memberMap = useMemo(() => {
    const map = new Map<number, MemberResponse>();
    for (const m of allMembers) map.set(m.id, m);
    return map;
  }, [allMembers]);

  // ── Client-side filtering ──────────────────────────────────

  const filteredData = useMemo(() => {
    let result = data;

    // Variant-based filtering
    if (variant === 'pending') {
      result = result.filter(t => t.validationStatus === 'Pending' || t.validationStatus === 'NeedsReview');
    } else if (variant === 'manual') {
      result = result.filter(t => t.entryMethod === 'Manual');
    }

    // Status checkboxes
    if (statusFilter.length > 0) {
      result = result.filter(t => statusFilter.includes(t.validationStatus));
    }

    // Provider
    if (filterProviderId !== '') {
      result = result.filter(t => t.providerId === filterProviderId);
    }

    // Category (from lines)
    if (filterCategoryId !== '') {
      result = result.filter(t =>
        t.lines?.some(l => l.genericArticle != null)
      );
    }

    // Member
    if (filterMemberId !== '') {
      result = result.filter(t => t.registeredByMemberId === filterMemberId);
    }

    // Date range
    if (fromDate) {
      result = result.filter(t => t.ticketDate >= fromDate);
    }
    if (toDate) {
      result = result.filter(t => t.ticketDate <= toDate);
    }

    // Search
    if (search.trim()) {
      const q = search.toLowerCase().trim();
      result = result.filter(t => {
        const prov = allProviders.find(p => p.id === t.providerId);
        const providerMatch = prov?.name.toLowerCase().includes(q);
        const ticketNumMatch = t.ticketNumber?.toLowerCase().includes(q);
        const descMatch = t.description?.toLowerCase().includes(q);
        return providerMatch || ticketNumMatch || descMatch;
      });
    }

    return result;
  }, [data, variant, statusFilter, filterProviderId, filterCategoryId, filterMemberId, fromDate, toDate, search, allProviders]);

  // ── Pagination ─────────────────────────────────────────────

  const totalPages = Math.max(1, Math.ceil(filteredData.length / PAGE_SIZE));
  const currentPage = Math.min(page, totalPages);
  const pagedData = filteredData.slice((currentPage - 1) * PAGE_SIZE, currentPage * PAGE_SIZE);

  // Reset page when filters change
  useEffect(() => { setPage(1); }, [search, statusFilter, filterProviderId, filterCategoryId, filterMemberId, fromDate, toDate, variant]);

  // ── Breadcrumb & title ─────────────────────────────────────

  const breadcrumb = [
    { label: 'Tickets', route: '/tickets' },
    { label: variant === 'pending' ? 'Pendientes' : variant === 'manual' ? 'Gastos manuales' : 'Todos' },
  ];

  const title = variant === 'pending'
    ? 'Pendientes de revisión'
    : variant === 'manual'
      ? 'Gastos manuales'
      : 'Tickets';

  // ── Status toggle helper ───────────────────────────────────

  function toggleStatus(status: ValidationStatus) {
    setStatusFilter(prev =>
      prev.includes(status) ? prev.filter(s => s !== status) : [...prev, status]
    );
  }

  function clearFilters() {
    setSearch('');
    setFromDate('');
    setToDate('');
    setFilterProviderId('');
    setFilterCategoryId('');
    setFilterMemberId('');
    setStatusFilter([]);
  }

  // ── Manual expense form helpers ────────────────────────────

  function resetForm() {
    setFormDate(todayString());
    setFormDescription('');
    setFormTotal('');
    setFormMemberId('');
    setFormCategoryId('');
    setFormProviderId('');
  }

  async function handleSaveManual() {
    if (!formDate || !formTotal || formMemberId === '') {
      toast.error('Fecha, importe y miembro son obligatorios');
      return;
    }
    setSaving(true);
    try {
      const total = parseFloat(formTotal) || 0;

      const req: CreateManualExpenseRequest = {
        ticketDate: formDate,
        registeredByMemberId: formMemberId as number,
        description: formDescription || null,
        taxBase: total,
        vatTotal: 0,
        total,
        lines: [],
      };

      await ticketApi.createManualExpense(req);
      toast.success('Gasto manual creado');
      setDrawerOpen(false);
      resetForm();
      fetchTickets();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al crear gasto');
    } finally {
      setSaving(false);
    }
  }

  // ── Render ─────────────────────────────────────────────────

  if (loading) return <div className="page-loading">Cargando...</div>;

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
            <button className="btn btn-primary" onClick={() => { resetForm(); setDrawerOpen(true); }}>
              <Icon name="plus" size={14} /> Nuevo gasto manual
            </button>
          </>
        }
      />

      <div className="page-content">
        <div className="filter-layout" data-filters-collapsed={filtersCollapsed}>
          {/* Filter sidebar */}
          <aside className="filter-panel">
            <div className="filter-panel-header">Filtros</div>

            <div className="field">
              <label className="label">Búsqueda</label>
              <input
                className="input input-search"
                placeholder="Proveedor, nº ticket..."
                value={search}
                onChange={e => setSearch(e.target.value)}
              />
            </div>

            <div className="field">
              <label className="label">Rango de fechas</label>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <input
                  className="input"
                  type="date"
                  value={fromDate}
                  onChange={e => setFromDate(e.target.value)}
                />
                <input
                  className="input"
                  type="date"
                  value={toDate}
                  onChange={e => setToDate(e.target.value)}
                />
              </div>
            </div>

            <div className="field">
              <label className="label">Proveedor</label>
              <select
                className="select"
                value={filterProviderId}
                onChange={e => setFilterProviderId(e.target.value ? Number(e.target.value) : '')}
              >
                <option value="">Todos</option>
                {allProviders.map(p => (
                  <option key={p.id} value={p.id}>{p.name}</option>
                ))}
              </select>
            </div>

            <div className="field">
              <label className="label">Categoría</label>
              <select
                className="select"
                value={filterCategoryId}
                onChange={e => setFilterCategoryId(e.target.value ? Number(e.target.value) : '')}
              >
                <option value="">Todas</option>
                {allCategories.map(c => (
                  <option key={c.id} value={c.id}>{c.name}</option>
                ))}
              </select>
            </div>

            <div className="field">
              <label className="label">Miembro</label>
              <select
                className="select"
                value={filterMemberId}
                onChange={e => setFilterMemberId(e.target.value ? Number(e.target.value) : '')}
              >
                <option value="">Todos</option>
                {allMembers.map(m => (
                  <option key={m.id} value={m.id}>{m.name}</option>
                ))}
              </select>
            </div>

            <div className="field">
              <label className="label">Estado</label>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                {(['Pending', 'Valid', 'Invalid', 'NeedsReview'] as ValidationStatus[]).map(s => (
                  <label key={s} style={{ display: 'flex', alignItems: 'center', gap: 8, fontSize: 13, cursor: 'pointer' }}>
                    <input
                      type="checkbox"
                      checked={statusFilter.includes(s)}
                      onChange={() => toggleStatus(s)}
                    />
                    <StatusBadge status={s} />
                  </label>
                ))}
              </div>
            </div>

            <button className="clear-btn" onClick={clearFilters}>
              Limpiar filtros
            </button>
          </aside>

          {/* Table area */}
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
                {pagedData.length === 0 ? (
                  <tr>
                    <td colSpan={8}>
                      <EmptyState
                        icon="search"
                        title="No hay tickets que coincidan con los filtros"
                        action={{ label: 'Limpiar filtros', onClick: clearFilters }}
                      />
                    </td>
                  </tr>
                ) : (
                  pagedData.map(t => {
                    const provider = allProviders.find(p => p.id === t.providerId);
                    const member = memberMap.get(t.registeredByMemberId);
                    const memberName = member?.name ?? '—';
                    const memberColor = getMemberColor(t.registeredByMemberId);
                    const handleSelect = () => navigate(`/tickets/${t.id}`);

                    return (
                      <tr
                        key={t.id}
                        className="selectable"
                        role="button"
                        tabIndex={0}
                        onClick={handleSelect}
                        onKeyDown={(e) => {
                          if (e.key === 'Enter' || e.key === ' ') {
                            e.preventDefault();
                            handleSelect();
                          }
                        }}
                      >
                        <td>
                          <div className="cell-strong">{formatDate(t.ticketDate)}</div>
                          <div className="text-muted text-xs">{formatTime(t.receivedDate)}</div>
                        </td>
                        <td>
                          <div className="cell-strong">{provider?.name || t.description || 'Manual'}</div>
                          {t.description && provider && (
                            <div className="text-muted text-xs">{t.description}</div>
                          )}
                        </td>
                        <td className="td-mono cell-muted">{t.ticketNumber || '—'}</td>
                        <td
                          className="td-numeric cell-strong"
                          style={{ color: t.type === 'Ingreso' ? 'var(--color-success)' : undefined }}
                        >
                          {formatSignedAmount(t.total, t.type)}
                        </td>
                        <td>
                          <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                            <Avatar name={memberName} color={memberColor} size="sm" />
                            <span>{memberName}</span>
                          </div>
                        </td>
                        <td>
                          <span className="chip">
                            <Icon name={getEntryMethodIcon(t.entryMethod)} size={11} />
                            {getEntryMethodLabel(t.entryMethod)}
                          </span>
                        </td>
                        <td><StatusBadge status={t.validationStatus} /></td>
                        <td><Icon name="chevronRight" size={14} className="text-muted" /></td>
                      </tr>
                    );
                  })
                )}
              </tbody>
            </table>

            {/* Pagination */}
            <div className="pagination">
              <span>Mostrando {pagedData.length} de {filteredData.length} tickets</span>
              <div className="pagination-pages">
                <button
                  className="page-btn"
                  disabled={currentPage <= 1}
                  aria-label="Página anterior"
                  title="Página anterior"
                  onClick={() => setPage(p => Math.max(1, p - 1))}
                >
                  <Icon name="chevronLeft" size={12} />
                </button>
                {Array.from({ length: totalPages }, (_, i) => i + 1)
                  .filter(p => p === 1 || p === totalPages || Math.abs(p - currentPage) <= 1)
                  .map((p, idx, arr) => (
                    <span key={p}>
                      {idx > 0 && arr[idx - 1] < p - 1 && (
                        <span key={`dots-${p}`} className="page-btn" style={{ border: 'none', cursor: 'default' }}>…</span>
                      )}
                      <button
                        className="page-btn"
                        data-active={p === currentPage ? 'true' : undefined}
                        onClick={() => setPage(p)}
                      >
                        {p}
                      </button>
                    </span>
                  ))
                }
                <button
                  className="page-btn"
                  disabled={currentPage >= totalPages}
                  aria-label="Página siguiente"
                  title="Página siguiente"
                  onClick={() => setPage(p => Math.min(totalPages, p + 1))}
                >
                  <Icon name="chevronRight" size={12} />
                </button>
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Manual expense drawer */}
      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title="Nuevo gasto manual"
        footer={
          <>
            <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>Cancelar</button>
            <button className="btn btn-primary" onClick={handleSaveManual} disabled={saving}>
              {saving ? 'Guardando...' : 'Guardar'}
            </button>
          </>
        }
      >
        <div className="field">
          <label className="label">Importe *</label>
          <input
            className="input"
            type="number"
            step="0.01"
            placeholder="0,00 €"
            value={formTotal}
            onChange={e => setFormTotal(e.target.value)}
          />
        </div>
        <div className="field">
          <label className="label">Fecha *</label>
          <input
            className="input"
            type="date"
            value={formDate}
            onChange={e => setFormDate(e.target.value)}
          />
        </div>
        <div className="field">
          <label className="label">Descripción</label>
          <input
            className="input"
            placeholder="Ej: Parking centro"
            value={formDescription}
            onChange={e => setFormDescription(e.target.value)}
          />
        </div>
        <div className="field">
          <label className="label">Proveedor</label>
          <select
            className="select"
            value={formProviderId}
            onChange={e => setFormProviderId(e.target.value ? Number(e.target.value) : '')}
          >
            <option value="">—</option>
            {allProviders.map(p => (
              <option key={p.id} value={p.id}>{p.name}</option>
            ))}
          </select>
        </div>
        <div className="field">
          <label className="label">Categoría</label>
          <select
            className="select"
            value={formCategoryId}
            onChange={e => setFormCategoryId(e.target.value ? Number(e.target.value) : '')}
          >
            <option value="">Sin categoría</option>
            {allCategories.map(c => (
              <option key={c.id} value={c.id}>{c.name}</option>
            ))}
          </select>
        </div>
        <div className="field">
          <label className="label">Miembro registrador *</label>
          <select
            className="select"
            value={formMemberId}
            onChange={e => setFormMemberId(e.target.value ? Number(e.target.value) : '')}
          >
            <option value="">Seleccionar...</option>
            {allMembers.map(m => (
              <option key={m.id} value={m.id}>{m.name}</option>
            ))}
          </select>
        </div>
      </Drawer>
    </>
  );
}
