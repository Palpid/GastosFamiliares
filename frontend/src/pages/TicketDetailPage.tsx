import { useState, useEffect, useCallback, useRef, useMemo } from 'react';
import { useParams, useNavigate, useLocation } from 'react-router-dom';
import { tickets, members, providers, locations, categories, genericArticles } from '../api/client';
import {
  UNIT_OPTIONS,
  type TicketDetailResponse,
  type MemberResponse,
  type ProviderResponse,
  type LocationResponse,
  type CategoryResponse,
  type GenericArticleResponse,
  type SaveTicketLineRequest,
  type ExpenseSplitResponse,
  type ContributionSplitResponse,
} from '../api/types';
import { Combobox } from '../components/Combobox';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import PageHeader from '../components/PageHeader';
import HeaderField from '../components/HeaderField';
import TicketReceipt from '../components/TicketReceipt';
import SplitBlock, { type SplitRow, type SplitMember } from '../components/SplitBlock';
import StatusBadge from '../components/StatusBadge';
import { getMemberColor, getCategoryColor } from '../utils/colors';
import toast from 'react-hot-toast';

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

function formatDate(iso: string): string {
  if (!iso) return '—';
  const d = new Date(normalizeTimestamp(iso));
  return d.toLocaleDateString('es-ES', { day: '2-digit', month: 'short', year: 'numeric' });
}

function formatTime(iso: string): string {
  if (!iso) return '';
  // receivedDate puede venir en ISO 8601 o en el formato espaciado de SQLite
  try {
    const d = new Date(normalizeTimestamp(iso));
    return d.toLocaleTimeString('es-ES', { hour: '2-digit', minute: '2-digit' });
  } catch {
    return '';
  }
}

function getConfidenceClass(confidence: number | null | undefined): string {
  if (confidence == null) return 'conf-high';
  if (confidence > 0.85) return 'conf-high';
  if (confidence > 0.6) return 'conf-mid';
  return 'conf-low';
}

function matchProvider(
  providerName: string,
  providers: ProviderResponse[],
): number | null {
  const normalized = providerName.trim().toLowerCase();
  if (!normalized) return null;

  // 1. Exact name match (case-insensitive)
  const exact = providers.find(p => p.name.toLowerCase() === normalized);
  if (exact) return exact.id;

  // 2. Check aliases (comma-separated, case-insensitive)
  for (const p of providers) {
    if (!p.aliases) continue;
    const aliasList = p.aliases.split(',').map(a => a.trim().toLowerCase());
    if (aliasList.includes(normalized)) return p.id;
  }

  // 3. Substring match: provider name contains the OCR text (for partial OCR results)
  const substring = providers.find(p => p.name.toLowerCase().includes(normalized));
  if (substring) return substring.id;

  return null;
}

type StatusAction = { status: string; label: string; icon: string; variant: string };
const STATUS_TRANSITIONS: Record<string, StatusAction[]> = {
  Pending: [
    { status: 'Valid', label: 'Validar', icon: 'check', variant: 'primary' },
    { status: 'Invalid', label: 'Rechazar', icon: 'x', variant: 'secondary' },
    { status: 'NeedsReview', label: 'Revisar', icon: 'eye', variant: 'secondary' },
  ],
  Valid: [
    { status: 'NeedsReview', label: 'Revisar', icon: 'eye', variant: 'secondary' },
  ],
  NeedsReview: [
    { status: 'Valid', label: 'Validar', icon: 'check', variant: 'primary' },
    { status: 'Invalid', label: 'Rechazar', icon: 'x', variant: 'secondary' },
  ],
  Invalid: [],
};

export function TicketDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const routerLocation = useLocation();
  const ticketId = Number(id);

  // Ticket IDs for prev/next navigation (passed from TicketsPage via router state)
  const routerIds: number[] = (routerLocation.state as { ticketIds?: number[] })?.ticketIds ?? [];
  const [ticketIds, setTicketIds] = useState<number[]>(routerIds);

  // Fetch IDs from API when router state is empty (direct URL navigation)
  useEffect(() => {
    if (routerIds.length > 0) return;
    tickets.getIds().then(ids => setTicketIds(ids)).catch(() => {});
  }, [routerIds.length]);

  const [ticket, setTicket] = useState<TicketDetailResponse | null>(null);
  const [imageUrl, setImageUrl] = useState<string | null>(null);
  const [allMembers, setAllMembers] = useState<MemberResponse[]>([]);
  const [allProviders, setAllProviders] = useState<ProviderResponse[]>([]);
  const [providerLocations, setProviderLocations] = useState<LocationResponse[]>([]);
  const [allCategories, setAllCategories] = useState<CategoryResponse[]>([]);
  const [allGenericArticles, setAllGenericArticles] = useState<GenericArticleResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  // Unified edit mode — gates header fields AND ticket lines together (T01:
  // previously only the header had a gate and the lines were always editable,
  // which was the inconsistency reported by users).
  const [editing, setEditing] = useState(false);
  const [description, setDescription] = useState('');
  const [ticketDate, setTicketDate] = useState('');
  const [taxBase, setTaxBase] = useState(0);
  const [vatTotal, setVatTotal] = useState(0);
  const [total, setTotal] = useState(0);
  const [providerId, setProviderId] = useState<number | ''>('');
  const [locationId, setLocationId] = useState<number | ''>('');
  const [ticketNumber, setTicketNumber] = useState('');
  const [cashier, setCashier] = useState('');
  const [lines, setLines] = useState<SaveTicketLineRequest[]>([]);

  // Splits state
  const [splitOpen, setSplitOpen] = useState(true);
  const [splitMode, setSplitMode] = useState<'pct' | 'eur'>('pct');
  const [expenseRows, setExpenseRows] = useState<SplitRow[]>([]);
  const [contributionRows, setContributionRows] = useState<SplitRow[]>([]);
  const splitsInitializedRef = useRef(false);

  // ── Data loading ────────────────────────────────────────────

  const loadData = useCallback(async () => {
    try {
      const detail = await tickets.getDetail(ticketId);
      setTicket(detail);
      setDescription(detail.description ?? '');
      setTicketDate(detail.ticketDate);
      setTaxBase(detail.taxBase);
      setVatTotal(detail.vatTotal);
      setTotal(detail.total);
      setProviderId(detail.providerId ?? '');
      setLocationId(detail.locationId ?? '');
      setTicketNumber(detail.ticketNumber ?? '');
      setCashier(detail.cashier ?? '');
      setLines(detail.lines.map((l) => ({
        id: l.id,
        originalText: l.originalText,
        specificArticle: l.specificArticle ?? null,
        genericArticle: l.genericArticle ?? null,
        category: l.category ?? null,
        quantity: l.quantity,
        unit: l.unit ?? 'U.',
        unitPrice: l.unitPrice,
        lineTotal: l.lineTotal,
        vatRate: l.vatRate,
      })));
      setExpenseRows(detail.expenseSplits.map((s) => ({
        memberId: s.memberId,
        pct: s.percentage,
        amount: s.amount,
      })));
      setContributionRows(detail.contributionSplits.map((s) => ({
        memberId: s.memberId,
        pct: s.percentage,
        amount: s.amount,
      })));
    } catch {
      toast.error('Error al cargar ticket');
      navigate('/tickets');
    } finally {
      setLoading(false);
    }
  }, [ticketId, navigate]);

  useEffect(() => { loadData(); }, [loadData]);

  // Load image
  useEffect(() => {
    if (!ticket?.imagePath) return;
    let url: string | null = null;
    tickets.getImage(ticketId)
      .then((blob) => {
        url = URL.createObjectURL(blob);
        setImageUrl(url);
      })
      .catch(() => { /* image not available */ });
    return () => { if (url) URL.revokeObjectURL(url); };
  }, [ticket?.imagePath, ticketId]);

  // Load members, providers, categories
  useEffect(() => {
    members.getAll().then(setAllMembers).catch(() => {});
    providers.getAll().then(setAllProviders).catch(() => {});
    categories.getAll().then(setAllCategories).catch(() => {});
    genericArticles.getAll().then(setAllGenericArticles).catch(() => {});
  }, []);

  // Load locations when provider changes
  useEffect(() => {
    if (!providerId) { setProviderLocations([]); return; }
    locations.getAll(providerId as number).then(setProviderLocations).catch(() => setProviderLocations([]));
  }, [providerId]);

  // Auto-match provider from OCR description
  const providerMatchedRef = useRef(false);
  useEffect(() => {
    if (providerMatchedRef.current) return;
    if (!ticket || allProviders.length === 0) return;
    if (providerId !== '') return;  // already has a provider

    const desc = ticket.description?.trim();
    if (!desc) return;

    const matchedId = matchProvider(desc, allProviders);
    if (matchedId !== null) {
      providerMatchedRef.current = true;
      setProviderId(matchedId);
    }
  }, [ticket, allProviders, providerId]);

  // Auto-match articles from equivalences on load
  const articleMatchedRef = useRef(false);
  useEffect(() => {
    if (articleMatchedRef.current) return;
    if (!ticket || allGenericArticles.length === 0) return;
    if (lines.length === 0) return;
    // Only auto-match lines that don't already have a generic article
    const needsMatch = lines.some(l => !l.genericArticle && (l.specificArticle || l.originalText));
    if (!needsMatch) return;

    articleMatchedRef.current = true;

    (async () => {
      const updated = [...lines];
      for (let i = 0; i < updated.length; i++) {
        const line = updated[i];
        if (line.genericArticle) continue;
        const text = line.specificArticle || line.originalText;
        if (!text) continue;
        try {
          const result = await tickets.normalize({ specificText: text });
          if (result.found && result.genericArticleName) {
            updated[i] = {
              ...updated[i],
              specificArticle: line.specificArticle || text,
              genericArticle: result.genericArticleName,
              category: result.categoryName ?? updated[i].category,
            };
          } else {
            // No equivalence found — still fill specificArticle from OCR
            if (!updated[i].specificArticle && updated[i].originalText) {
              updated[i] = { ...updated[i], specificArticle: updated[i].originalText };
            }
          }
        } catch {
          // best effort — don't block page load
        }
      }
      setLines(updated);
    })();
  }, [ticket, allGenericArticles, lines]);

  // Generate default equal splits when ticket + members loaded but splits empty
  useEffect(() => {
    if (splitsInitializedRef.current) return;
    if (!ticket || allMembers.length === 0) return;
    if (expenseRows.length > 0 || contributionRows.length > 0) return;

    const activeMembers = allMembers.filter(m => m.isActive);
    if (activeMembers.length === 0) return;

    const count = activeMembers.length;
    const basePct = Math.round((100 / count) * 10) / 10;
    const baseAmount = Math.round((ticket.total / count) * 100) / 100;

    const rows: SplitRow[] = activeMembers.map((m, i) => {
      if (i === count - 1) {
        const usedPct = basePct * (count - 1);
        const usedAmount = baseAmount * (count - 1);
        return {
          memberId: m.id,
          pct: Math.round((100 - usedPct) * 10) / 10,
          amount: Math.round((ticket.total - usedAmount) * 100) / 100,
        };
      }
      return { memberId: m.id, pct: basePct, amount: baseAmount };
    });

    splitsInitializedRef.current = true;
    setExpenseRows(rows);

    // For Telegram tickets, contribution defaults to 100% the registering member
    if (ticket.entryMethod === 'Telegram' && ticket.registeredByMemberId) {
      const contributionRows: SplitRow[] = activeMembers.map((m) => ({
        memberId: m.id,
        pct: m.id === ticket.registeredByMemberId ? 100 : 0,
        amount: m.id === ticket.registeredByMemberId ? ticket.total : 0,
      }));
      setContributionRows(contributionRows);
    } else {
      setContributionRows(rows);
    }
  }, [ticket, allMembers]);

  // ── Derived values ──────────────────────────────────────────

  const currentProvider = useMemo(
    () => allProviders.find(p => p.id === providerId),
    [allProviders, providerId],
  );

  const currentLocation = useMemo(
    () => providerLocations.find(l => l.id === locationId),
    [providerLocations, locationId],
  );

  const registeredMember = useMemo(
    () => allMembers.find(m => m.id === ticket?.registeredByMemberId),
    [allMembers, ticket?.registeredByMemberId],
  );

  const vatBreakdown = useMemo(() => {
    const map = new Map<number, number>();
    for (const line of lines) {
      if (line.vatRate == null || line.lineTotal == null) continue;
      map.set(line.vatRate, (map.get(line.vatRate) ?? 0) + line.lineTotal);
    }
    return Array.from(map.entries())
      .map(([rate, base]) => ({ rate, base, cuota: +(base * rate / 100).toFixed(2) }))
      .sort((a, b) => b.rate - a.rate);
  }, [lines]);

  const splitMembers: SplitMember[] = useMemo(
    () => allMembers
      .filter(m => m.isActive)
      .map(m => ({ id: m.id, name: m.name, color: getMemberColor(m.id) })),
    [allMembers],
  );

  const expSum = expenseRows.reduce((a, r) => a + r.pct, 0);
  const contSum = contributionRows.reduce((a, r) => a + r.pct, 0);

  // Prev/next navigation
  const currentIndex = ticketIds.indexOf(ticketId);
  const prevId = currentIndex > 0 ? ticketIds[currentIndex - 1] : null;
  const nextId = currentIndex >= 0 && currentIndex < ticketIds.length - 1 ? ticketIds[currentIndex + 1] : null;

  // ── Line helpers ────────────────────────────────────────────

  function updateLine(idx: number, field: keyof SaveTicketLineRequest, value: string | number | null) {
    setLines((prev) => {
      const next = [...prev];
      next[idx] = { ...next[idx], [field]: value };
      if (field === 'quantity' || field === 'unitPrice') {
        const q = field === 'quantity' ? Number(value) : Number(next[idx].quantity);
        const p = field === 'unitPrice' ? Number(value) : Number(next[idx].unitPrice);
        next[idx].lineTotal = +(q * p).toFixed(2);
      }
      if (field === 'genericArticle' && value) {
        const ga = allGenericArticles.find(g => g.name.toLowerCase() === String(value).toLowerCase());
        if (ga) {
          const cat = allCategories.find(c => c.id === ga.categoryId);
          next[idx].category = cat?.name ?? null;
        }
      }
      return next;
    });
  }

  function addLine() {
    setLines((prev) => [...prev, {
      originalText: '',
      specificArticle: null,
      genericArticle: null,
      category: null,
      quantity: 1,
      unit: 'U.',
      unitPrice: 0,
      lineTotal: 0,
      vatRate: 21,
    }]);
  }

  function removeLine(idx: number) {
    setLines((prev) => prev.filter((_, i) => i !== idx));
  }

  async function handleNormalize(idx: number) {
    const line = lines[idx];
    if (!line.specificArticle && !line.originalText) return;
    try {
      const result = await tickets.normalize({
        specificText: line.specificArticle || line.originalText,
        genericArticleName: line.genericArticle || null,
      });
      if (result.found && result.genericArticleName) {
        updateLine(idx, 'genericArticle', result.genericArticleName);
        if (result.categoryName) {
          updateLine(idx, 'category', result.categoryName);
        }
        toast.success(`→ ${result.genericArticleName}`);
      } else {
        toast('Sin equivalencia encontrada', { icon: 'ℹ' });
      }
    } catch {
      toast.error('Error al normalizar');
    }
  }

  // ── Save ────────────────────────────────────────────────────

  // T01: single source of truth for "would this action silently discard
  // pending edits" — used by prev/next navigation, the breadcrumb and
  // delete, so the only way out of edit mode without saving is an
  // explicit, confirmed choice.
  function confirmPendingChanges(): boolean {
    if (!editing) return true;
    return window.confirm('Hay cambios sin guardar en este ticket. Si continúas, se perderán. ¿Quieres continuar?');
  }

  // T11/051: the browser's native Back/Forward button bypassed every guard above —
  // `confirmPendingChanges()` only runs from this component's own onClick handlers
  // (prev/next, breadcrumb, delete), but a `popstate` event fires with no onClick in
  // the loop, so pressing Back while editing silently discarded the pending edits.
  // Standard manual-guard pattern for a plain `BrowserRouter` (no data router here,
  // so `useBlocker`/`unstable_usePrompt` aren't available): re-push the current URL
  // to neutralize the back navigation that already happened, then ask; only actually
  // go back if the user confirms. Only attached while there's something to protect.
  useEffect(() => {
    if (!editing) return;

    function handlePopState() {
      window.history.pushState(null, '', window.location.href);
      if (confirmPendingChanges()) {
        navigate(-1);
      }
    }

    window.addEventListener('popstate', handlePopState);
    return () => window.removeEventListener('popstate', handlePopState);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- confirmPendingChanges reads `editing` directly from closure; `editing` is already the effect's own dependency.
  }, [editing, navigate]);

  // T11/051: tab-close/refresh/typed-URL-navigation had zero protection either —
  // the standard native `beforeunload` guard (the browser renders its own "leave
  // site?" dialog; we don't control its wording).
  useEffect(() => {
    if (!editing) return;

    function handleBeforeUnload(e: BeforeUnloadEvent) {
      e.preventDefault();
      e.returnValue = '';
    }

    window.addEventListener('beforeunload', handleBeforeUnload);
    return () => window.removeEventListener('beforeunload', handleBeforeUnload);
  }, [editing]);

  async function handleCancelEdit() {
    setEditing(false);
    // Reset the "ran once per mount" auto-match guards so loadData() below
    // re-derives provider/article matches and default splits exactly as it
    // would on a fresh page load, instead of leaving stale empty splits
    // behind (the refs would otherwise block these effects from ever
    // running again on this already-mounted component instance).
    providerMatchedRef.current = false;
    articleMatchedRef.current = false;
    splitsInitializedRef.current = false;
    await loadData();
  }

  async function handleSave() {
    setSaving(true);
    try {
      const expenseSplits: ExpenseSplitResponse[] = expenseRows.map((e) => ({
        id: 0,
        memberId: e.memberId,
        percentage: e.pct,
        amount: e.amount,
      }));
      const contributionSplits: ContributionSplitResponse[] = contributionRows.map((e) => ({
        id: 0,
        memberId: e.memberId,
        percentage: e.pct,
        amount: e.amount,
      }));

      const result = await tickets.saveReview(ticketId, {
        providerId: providerId || null,
        locationId: locationId || null,
        ticketNumber: ticketNumber || null,
        cashier: cashier || null,
        taxBase,
        vatTotal,
        total,
        description: description || null,
        lines,
        expenseSplits,
        contributionSplits,
      });
      setTicket(result);
      setEditing(false);
      toast.success('Cambios guardados');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    } finally {
      setSaving(false);
    }
  }

  // ── Status transitions ──────────────────────────────────────

  async function handleDelete() {
    if (!confirmPendingChanges()) return;
    if (!window.confirm('¿Eliminar este ticket?')) return;
    try {
      await tickets.delete(ticketId);
      toast.success('Ticket eliminado');
      navigate('/tickets');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  }

  async function handleStatusTransition(status: string) {
    try {
      await tickets.updateStatus(ticketId, { status });
      await loadData();
      toast.success(`Estado cambiado`);
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al cambiar estado');
    }
  }

  // T01: PageHeader renders the "Tickets" breadcrumb as a plain onClick
  // anchor with no href (not a <Link>), and PageHeader.tsx itself is out of
  // scope for this task, so it cannot take an onNavigate override. Guard it
  // here instead: capture the click before it reaches the anchor's own
  // onClick and swallow it if the user declines to discard pending changes.
  function handleBreadcrumbClickCapture(e: React.MouseEvent<HTMLDivElement>) {
    const target = e.target as HTMLElement;
    if (!target.closest('a.breadcrumb-item')) return;
    if (!confirmPendingChanges()) {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  // The line.category field is a string (category name from API).
  // We look up the category by name to get its ID for color.
  function getCategoryColorDot(catName: string | null): React.ReactNode {
    if (!catName) return <span className="text-muted text-xs">—</span>;
    // Try to find category by name to get ID for color
    const cat = allCategories.find(c => c.name === catName);
    const color = cat ? getCategoryColor(cat.id) : 'var(--ink-4)';
    return (
      <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, fontSize: 12 }}>
        <span style={{ width: 6, height: 6, borderRadius: 50, background: color }} />
        {catName}
      </span>
    );
  }

  // ── Render ──────────────────────────────────────────────────

  if (loading) return <div className="page-loading">Cargando...</div>;
  if (!ticket) return <div className="page-loading">Ticket no encontrado</div>;

  // Receipt props
  const receiptLines = lines.map(l => ({
    text: l.originalText || l.specificArticle || '—',
    qty: l.quantity,
    unit: l.unit ?? 'U.',
    total: l.lineTotal,
  }));

  const receivedDate = ticket.receivedDate ? formatDate(ticket.receivedDate) : formatDate(ticket.ticketDate);
  const receivedTime = ticket.receivedDate ? formatTime(ticket.receivedDate) : '';

  return (
    <>
      <div onClickCapture={handleBreadcrumbClickCapture}>
        <PageHeader
          breadcrumb={[
            { label: 'Tickets', route: '/tickets' },
            { label: currentProvider?.name || 'Manual' },
            { label: formatDate(ticket.ticketDate) },
          ]}
          actions={
            <>
              <span
                className="chip"
                style={ticket.type === 'Ingreso' ? { color: 'var(--color-success)', borderColor: 'var(--color-success)' } : undefined}
              >
                {ticket.type === 'Ingreso' ? 'Ingreso' : 'Gasto'}
              </span>
              <div style={{ display: 'flex', gap: 2 }}>
                <button
                  className="btn btn-secondary btn-icon"
                  disabled={!prevId}
                  aria-label="Ticket anterior"
                  title="Ticket anterior"
                  onClick={() => {
                    if (!prevId) return;
                    if (!confirmPendingChanges()) return;
                    navigate(`/tickets/${prevId}`, { state: { ticketIds } });
                  }}
                >
                  <Icon name="chevronLeft" size={14} />
                </button>
                <button
                  className="btn btn-secondary btn-icon"
                  disabled={!nextId}
                  aria-label="Ticket siguiente"
                  title="Ticket siguiente"
                  onClick={() => {
                    if (!nextId) return;
                    if (!confirmPendingChanges()) return;
                    navigate(`/tickets/${nextId}`, { state: { ticketIds } });
                  }}
                >
                  <Icon name="chevronRight" size={14} />
                </button>
              </div>
              {(STATUS_TRANSITIONS[ticket.validationStatus] ?? []).map((action) => (
                <button
                  key={action.status}
                  className={`btn btn-${action.variant}`}
                  onClick={() => handleStatusTransition(action.status)}
                >
                  <Icon name={action.icon} size={14} /> {action.label}
                </button>
              ))}
              {editing ? (
                <>
                  <button className="btn btn-secondary" onClick={handleCancelEdit} disabled={saving}>
                    <Icon name="x" size={14} /> Cancelar
                  </button>
                  <button className="btn btn-primary" onClick={handleSave} disabled={saving}>
                    {saving ? 'Guardando...' : <><Icon name="check" size={14} /> Guardar</>}
                  </button>
                </>
              ) : (
                <button className="btn btn-secondary" onClick={() => setEditing(true)}>
                  <Icon name="edit" size={14} /> Editar
                </button>
              )}
              <button className="btn btn-secondary" onClick={handleDelete}>
                <Icon name="trash" size={14} /> Eliminar
              </button>
            </>
          }
        />
      </div>

      <div className="page-content">
        <div className="ticket-detail-body">
          {/* ── Left Column (sticky) ──────────────────────────── */}
          <div className="ticket-detail-left">
            {/* Image card */}
            <div className="card">
              <div className="card-header">
                <Icon name="fileImage" size={14} style={{ color: 'var(--ink-4)' }} />
                <span className="card-title">Imagen original</span>
                <div className="card-actions">
                  {imageUrl && (
                    <>
                      <a
                        className="btn btn-ghost btn-sm btn-icon"
                        href={imageUrl}
                        download={`ticket-${ticketId}.jpg`}
                        title="Descargar"
                        aria-label="Descargar imagen del ticket"
                      >
                        <Icon name="download" size={14} />
                      </a>
                      <button
                        className="btn btn-ghost btn-sm btn-icon"
                        title="Ampliar"
                        aria-label="Ampliar imagen del ticket"
                        onClick={() => window.open(imageUrl, '_blank')}
                      >
                        <Icon name="eye" size={14} />
                      </button>
                    </>
                  )}
                </div>
              </div>
              <div style={{ padding: 14, background: 'var(--bg-sunken)' }}>
                {imageUrl ? (
                  <img
                  src={imageUrl}
                  alt={`Imagen original del ticket${currentProvider?.name ? ` de ${currentProvider.name}` : ''} del ${formatDate(ticket.ticketDate)}`}
                  style={{ width: '100%', borderRadius: 6 }}
                />
                ) : (
                  <TicketReceipt
                    provider={currentProvider?.name}
                    location={currentLocation?.name}
                    address={currentLocation?.address ?? undefined}
                    date={formatDate(ticket.ticketDate)}
                    time={receivedTime}
                    ticketNum={ticketNumber || undefined}
                    cashier={cashier || undefined}
                    lines={receiptLines}
                    taxBase={taxBase}
                    vatTotal={vatTotal}
                    total={total}
                    isIncome={ticket.type === 'Ingreso'}
                  />
                )}
              </div>
              <div style={{
                padding: '10px 14px',
                borderTop: '1px solid var(--line)',
                display: 'flex',
                gap: 8,
                fontSize: 11.5,
                color: 'var(--ink-3)',
              }}>
                <Icon name="info" size={12} />
                Recibido por Telegram el {receivedDate}{receivedTime ? ` a las ${receivedTime}` : ''}
              </div>
            </div>

            {/* Confidence card */}
            {ticket.confidence != null && (
              <div className="card" style={{ marginTop: 12 }}>
                <div className="card-body" style={{ padding: 14 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
                    <Icon name="sparkles" size={14} style={{ color: 'var(--accent)' }} />
                    <span style={{ fontWeight: 500, fontSize: 13 }}>Confianza de lectura</span>
                    <span className="text-muted text-xs" style={{ marginLeft: 'auto' }}>
                      {Math.round(ticket.confidence * 100)}%
                    </span>
                  </div>
                  <div className="bar-track">
                    <div
                      className="bar-fill"
                      style={{
                        width: `${ticket.confidence * 100}%`,
                        background: ticket.confidence > 0.85 ? 'var(--ok)' : ticket.confidence > 0.6 ? 'var(--warn)' : 'var(--danger)',
                      }}
                    />
                  </div>
                  <div className="text-xs text-muted" style={{ marginTop: 8 }}>Procesado por OpenAI Vision</div>
                </div>
              </div>
            )}
          </div>

          {/* ── Right Column ──────────────────────────────────── */}
          <div className="ticket-detail-right">
            {/* Status banner for Pending */}
            {ticket.validationStatus === 'Pending' && (
              <div style={{
                padding: '12px 16px',
                background: 'var(--warn-bg)',
                borderRadius: 'var(--r-md)',
                display: 'flex',
                alignItems: 'center',
                gap: 10,
                fontSize: 13,
              }}>
                <Icon name="alert" size={16} style={{ color: 'var(--warn)' }} />
                <div style={{ flex: 1 }}>
                  <div style={{ fontWeight: 500, color: 'var(--warn)' }}>Pendiente de validación</div>
                  <div className="text-xs" style={{ color: 'var(--ink-2)', marginTop: 2 }}>
                    Revisa la cabecera y las líneas antes de validar el ticket.
                  </div>
                </div>
              </div>
            )}

            {/* Header card */}
            <div className="card">
              <div className="card-header">
                <span className="card-title">Cabecera del ticket</span>
                <div className="card-actions">
                  <StatusBadge status={ticket.validationStatus} />
                </div>
              </div>
              <div className="card-body">
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 14 }}>
                  {/* Provider */}
                  {editing ? (
                    <div>
                      <div className="label" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                        <Icon name="shoppingCart" size={11} /> Proveedor
                      </div>
                      <select
                        className="input field-editing"
                        value={providerId}
                        onChange={(e) => {
                          const val = e.target.value ? Number(e.target.value) : '';
                          setProviderId(val);
                          setLocationId('');
                        }}
                      >
                        <option value="">Sin proveedor</option>
                        {allProviders.map(p => (
                          <option key={p.id} value={p.id}>{p.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : (
                    <HeaderField label="Proveedor" value={currentProvider?.name || '—'} icon="shoppingCart" />
                  )}

                  {/* Location */}
                  {editing ? (
                    <div>
                      <div className="label" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                        <Icon name="mapPin" size={11} /> Local
                      </div>
                      <select
                        className="input field-editing"
                        value={locationId}
                        onChange={(e) => setLocationId(e.target.value ? Number(e.target.value) : '')}
                      >
                        <option value="">Sin local</option>
                        {providerLocations.map(l => (
                          <option key={l.id} value={l.id}>{l.name}</option>
                        ))}
                      </select>
                    </div>
                  ) : (
                    <HeaderField label="Local" value={currentLocation?.name || '—'} icon="mapPin" />
                  )}

                  {/* Date */}
                  {editing ? (
                    <div>
                      <div className="label" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
                        <Icon name="calendar" size={11} /> Fecha
                      </div>
                      <input
                        className="input field-editing"
                        type="date"
                        value={ticketDate}
                        onChange={(e) => setTicketDate(e.target.value)}
                      />
                    </div>
                  ) : (
                    <HeaderField
                      label="Fecha"
                      value={formatDate(ticketDate) + (receivedTime ? ` · ${receivedTime}` : '')}
                      icon="calendar"
                    />
                  )}

                  {/* Ticket number */}
                  <HeaderField
                    label="Nº ticket"
                    value={ticketNumber || '—'}
                    editing={editing}
                    mono
                    onChange={setTicketNumber}
                  />

                  {/* Cashier */}
                  <HeaderField
                    label="Cajero / Mesa"
                    value={cashier || '—'}
                    editing={editing}
                    onChange={setCashier}
                  />

                  {/* Registered by — always display-only */}
                  <HeaderField
                    label="Registrado por"
                    value={registeredMember?.name || '—'}
                    editing={false}
                    avatar={registeredMember ? {
                      name: registeredMember.name,
                      color: getMemberColor(registeredMember.id),
                    } : undefined}
                  />

                  {/* Tax base */}
                  <HeaderField
                    label="Base imponible"
                    value={formatCurrency(taxBase)}
                    editing={editing}
                    numeric
                    onChange={(v) => setTaxBase(parseFloat(v) || 0)}
                  />

                  {/* VAT */}
                  <HeaderField
                    label="IVA"
                    value={formatCurrency(vatTotal)}
                    editing={editing}
                    numeric
                    onChange={(v) => setVatTotal(parseFloat(v) || 0)}
                  />

                  {/* Total */}
                  <HeaderField
                    label="Total"
                    value={ticket.type === 'Ingreso' ? `+${formatCurrency(total)}` : formatCurrency(total)}
                    editing={editing}
                    numeric
                    strong
                    valueColor={ticket.type === 'Ingreso' ? 'var(--color-success)' : undefined}
                    onChange={(v) => setTotal(parseFloat(v) || 0)}
                  />
                </div>

                {/* VAT breakdown by rate */}
                {!editing && vatBreakdown.length > 0 && (
                  <div style={{ marginTop: 14, borderTop: '1px solid var(--line)', paddingTop: 10 }}>
                    <div style={{ fontSize: 10, textTransform: 'uppercase', color: 'var(--ink-3)', marginBottom: 6, letterSpacing: 0.5 }}>
                      Desglose de IVA
                    </div>
                    {vatBreakdown.map(({ rate, base, cuota }) => (
                      <div key={rate} style={{ display: 'flex', justifyContent: 'space-between', padding: '2px 0' }}>
                        <span style={{ color: 'var(--ink-2)', fontSize: 12 }}>IVA {rate}%</span>
                        <span style={{ color: 'var(--ink-3)', fontSize: 12, fontVariantNumeric: 'tabular-nums' }}>
                          Base {formatCurrency(base)} · Cuota {formatCurrency(cuota)}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            </div>

            {/* Lines card */}
            <div className="card">
              <div className="card-header">
                <span className="card-title">Líneas del ticket</span>
                <span className="text-muted text-xs">{lines.length} productos</span>
                {editing && (
                  <div className="card-actions">
                    <button className="btn btn-ghost btn-sm" onClick={addLine}>
                      <Icon name="plus" size={12} /> Añadir línea
                    </button>
                  </div>
                )}
              </div>
              <div className="table-wrap">
                <table className="table" style={{ fontSize: 12.5 }}>
                  <thead>
                    <tr>
                      <th style={{ width: 18 }}></th>
                      <th>Texto leído</th>
                      <th>Artículo específico</th>
                      <th>Genérico</th>
                      <th>Categoría</th>
                      <th className="td-numeric">Cant.</th>
                      <th className="td-numeric">Unidad</th>
                      <th className="td-numeric">P.U.</th>
                      <th className="td-numeric">Total</th>
                      <th className="td-numeric">IVA</th>
                      {editing && <th></th>}
                    </tr>
                  </thead>
                  <tbody>
                    {lines.length === 0 ? (
                      <tr>
                        <td colSpan={editing ? 11 : 10}>
                          <EmptyState
                            icon="receipt"
                            title="Sin líneas registradas"
                            action={editing ? { label: 'Añadir línea', onClick: addLine } : undefined}
                          />
                        </td>
                      </tr>
                    ) : lines.map((line, idx) => (
                      <tr key={idx}>
                        {/* Confidence dot */}
                        <td>
                          <span className={`conf-dot ${getConfidenceClass(
                            (ticket?.lines?.[idx] as { confidence?: number | null })?.confidence
                          )}`} />
                        </td>
                        {/* Original text */}
                        <td>
                          {editing ? (
                            <input
                              type="text"
                              className="line-field"
                              aria-label="Texto leído"
                              value={line.originalText}
                              onChange={(e) => updateLine(idx, 'originalText', e.target.value)}
                              style={{
                                fontFamily: 'var(--font-mono)',
                                fontSize: 11,
                                color: 'var(--ink-3)',
                                width: '100%',
                              }}
                            />
                          ) : (
                            <span style={{ fontFamily: 'var(--font-mono)', fontSize: 11, color: 'var(--ink-3)' }}>
                              {line.originalText || '—'}
                            </span>
                          )}
                        </td>
                        {/* Specific article */}
                        <td>
                          {editing ? (
                            <input
                              type="text"
                              className="line-field"
                              aria-label="Artículo específico"
                              value={line.specificArticle ?? ''}
                              onChange={(e) => updateLine(idx, 'specificArticle', e.target.value || null)}
                              style={{ width: '100%', fontSize: 12.5 }}
                            />
                          ) : (
                            <span>{line.specificArticle || '—'}</span>
                          )}
                        </td>
                        {/* Generic article (Combobox + normalize, edit only) */}
                        <td>
                          {editing ? (
                            <div style={{ display: 'flex', alignItems: 'center', gap: 4 }}>
                              <div style={{ flex: 1, minWidth: 0 }}>
                                <Combobox
                                  value={line.genericArticle ?? ''}
                                  onChange={(v) => {
                                    updateLine(idx, 'genericArticle', v || null);
                                    // Auto-create equivalence when a generic article is selected
                                    if (v) {
                                      const text = line.specificArticle || line.originalText;
                                      if (text) {
                                        tickets.normalize({ specificText: text, genericArticleName: v }).catch(() => {});
                                      }
                                    }
                                  }}
                                  placeholder="Buscar..."
                                />
                              </div>
                              <button
                                className="btn btn-ghost btn-icon btn-sm"
                                onClick={() => handleNormalize(idx)}
                                title="Normalizar"
                                aria-label={`Normalizar artículo de la línea ${idx + 1}`}
                                style={{ flexShrink: 0 }}
                              >
                                <Icon name="refresh" size={11} />
                              </button>
                            </div>
                          ) : (
                            <span>{line.genericArticle || '—'}</span>
                          )}
                        </td>
                        {/* Category */}
                        <td>{getCategoryColorDot(line.category ?? null)}</td>
                        {/* Quantity */}
                        <td className="td-numeric tabular">
                          {editing ? (
                            <input
                              type="number"
                              step="1"
                              className="line-field"
                              value={line.quantity}
                              onChange={(e) => updateLine(idx, 'quantity', parseFloat(e.target.value) || 0)}
                              style={{
                                width: 40,
                                textAlign: 'right',
                                fontVariantNumeric: 'tabular-nums',
                                fontSize: 12.5,
                              }}
                            />
                          ) : (
                            <span style={{ fontVariantNumeric: 'tabular-nums' }}>{line.quantity}</span>
                          )}
                        </td>
                        {/* Unit */}
                        <td className="td-numeric tabular">
                          {editing ? (
                            <select
                              value={line.unit ?? 'U.'}
                              onChange={(e) => updateLine(idx, 'unit', e.target.value)}
                              title="Unidad de medida"
                              aria-label={`Unidad de medida de la línea ${idx + 1}`}
                              className="line-field"
                              style={{
                                width: 48,
                                textAlign: 'right',
                                fontVariantNumeric: 'tabular-nums',
                                fontSize: 12.5,
                              }}
                            >
                              {UNIT_OPTIONS.map((u) => (
                                <option key={u} value={u}>{u}</option>
                              ))}
                            </select>
                          ) : (
                            <span style={{ fontVariantNumeric: 'tabular-nums' }}>{line.unit ?? 'U.'}</span>
                          )}
                        </td>
                        {/* Unit price */}
                        <td className="td-numeric tabular">
                          {editing ? (
                            <input
                              type="number"
                              step="0.01"
                              className="line-field"
                              value={line.unitPrice}
                              onChange={(e) => updateLine(idx, 'unitPrice', parseFloat(e.target.value) || 0)}
                              style={{
                                width: 60,
                                textAlign: 'right',
                                fontVariantNumeric: 'tabular-nums',
                                fontSize: 12.5,
                              }}
                            />
                          ) : (
                            <span style={{ fontVariantNumeric: 'tabular-nums' }}>{formatCurrency(line.unitPrice)}</span>
                          )}
                        </td>
                        {/* Line total */}
                        <td className="td-numeric tabular cell-strong">
                          {formatCurrency(line.lineTotal)}
                        </td>
                        {/* VAT */}
                        <td className="td-numeric">
                          {editing ? (
                            <input
                              type="number"
                              step="1"
                              className="line-field"
                              value={line.vatRate}
                              onChange={(e) => updateLine(idx, 'vatRate', parseFloat(e.target.value) || 0)}
                              style={{
                                width: 40,
                                textAlign: 'right',
                                fontVariantNumeric: 'tabular-nums',
                                fontSize: 11.5,
                                color: 'var(--ink-3)',
                              }}
                            />
                          ) : (
                            <span style={{ fontVariantNumeric: 'tabular-nums', fontSize: 11.5, color: 'var(--ink-3)' }}>
                              {line.vatRate}%
                            </span>
                          )}
                        </td>
                        {/* Delete (edit only) */}
                        {editing && (
                          <td>
                            <button
                              className="btn btn-ghost btn-icon btn-sm"
                              onClick={() => removeLine(idx)}
                              title="Eliminar línea"
                              aria-label={`Eliminar línea ${idx + 1}`}
                            >
                              <Icon name="trash" size={12} />
                            </button>
                          </td>
                        )}
                      </tr>
                    ))}
                  </tbody>
                  {lines.length > 0 && (
                    <tfoot>
                      <tr style={{ background: 'var(--bg-sunken)', fontWeight: 600 }}>
                        <td colSpan={8} style={{ textAlign: 'right', padding: '10px 14px' }}>
                          Total ticket
                        </td>
                        <td className="td-numeric tabular" style={{ padding: '10px 14px' }}>
                          {formatCurrency(total)}
                        </td>
                        <td colSpan={editing ? 2 : 1}></td>
                      </tr>
                    </tfoot>
                  )}
                </table>
              </div>
            </div>

            {/* Splits card */}
            <div className="card">
              <button
                className="card-header"
                style={{ width: '100%', cursor: 'pointer', background: 'none', border: 'none', textAlign: 'left' }}
                onClick={() => setSplitOpen(!splitOpen)}
              >
                <Icon name={splitOpen ? 'chevronDown' : 'chevronRight'} size={14} style={{ color: 'var(--ink-4)' }} />
                <span className="card-title">Repartos</span>
                <span className="text-muted text-xs" style={{ marginLeft: 8 }}>
                  {ticket.type !== 'Ingreso' && (
                    <>
                      Gasto: {expenseRows.map(e => {
                        const m = splitMembers.find(s => s.id === e.memberId);
                        return `${m?.name ?? '?'} ${Math.round(e.pct)}%`;
                      }).join(' · ')}
                      {' · '}
                    </>
                  )}
                  Aportación: {contributionRows.map(c => {
                    const m = splitMembers.find(s => s.id === c.memberId);
                    return `${m?.name ?? '?'} ${Math.round(c.pct)}%`;
                  }).join(' · ')}
                </span>
                <div className="card-actions" onClick={(e) => e.stopPropagation()}>
                  <div className="segmented">
                    <button
                      data-active={splitMode === 'pct'}
                      onClick={() => setSplitMode('pct')}
                    >
                      %
                    </button>
                    <button
                      data-active={splitMode === 'eur'}
                      onClick={() => setSplitMode('eur')}
                    >
                      €
                    </button>
                  </div>
                </div>
              </button>
              {splitOpen && (
                <div style={{ display: 'grid', gridTemplateColumns: ticket.type === 'Ingreso' ? '1fr' : '1fr 1fr', gap: 16 }} className="card-body">
                  {ticket.type !== 'Ingreso' && (
                    <SplitBlock
                      title="Gasto"
                      subtitle="Quién consume / asume"
                      icon="shoppingCart"
                      color="var(--accent)"
                      rows={expenseRows}
                      setRows={setExpenseRows}
                      total={total}
                      mode={splitMode}
                      sumPct={expSum}
                      availableMembers={splitMembers}
                    />
                  )}
                  <SplitBlock
                    title="Aportación"
                    subtitle={ticket.type === 'Ingreso' ? 'A quién pertenece este ingreso' : 'Quién paga / aporta'}
                    icon="trendingUp"
                    color="var(--ok)"
                    rows={contributionRows}
                    setRows={setContributionRows}
                    total={total}
                    mode={splitMode}
                    sumPct={contSum}
                    availableMembers={splitMembers}
                  />
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </>
  );
}
