import { useState, useEffect, useCallback, useMemo } from 'react';
import { useParams, useNavigate } from 'react-router-dom';
import { bankStatementImports } from '../api/client';
import type {
  ImportReviewResponse,
  ImportReviewRecord,
} from '../api/types';
import PageHeader from '../components/PageHeader';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import toast from 'react-hot-toast';

// ── Badge helpers ────────────────────────────────────────────────────────────

function StatusBadge({ status }: { status: string }) {
  switch (status) {
    case 'Pending':
      return <span className="chip" style={{ background: 'var(--bg-sunken)', color: 'var(--ink-3)' }}>Pendiente</span>;
    case 'Imported':
      return <span className="chip" style={{ background: '#e8f5e9', color: '#2e7d32', borderColor: '#a5d6a7' }}>Importado</span>;
    case 'Duplicate':
      return <span className="chip" style={{ background: '#fff8e1', color: '#f57f17', borderColor: '#ffe082' }}>Duplicado</span>;
    case 'Rejected':
      return <span className="chip" style={{ background: '#fce4ec', color: '#c62828', borderColor: '#ef9a9a' }}>Rechazado</span>;
    default:
      return <span className="chip">{status}</span>;
  }
}

function DuplicateBadge({ record }: { record: ImportReviewRecord }) {
  if (!record.isDuplicate) return null;
  return (
    <span
      className="chip"
      style={{ background: '#fff8e1', color: '#f57f17', borderColor: '#ffe082', cursor: 'help' }}
      title={record.duplicateOfRecordId
        ? `Duplicado del registro #${record.duplicateOfRecordId}`
        : 'Registro duplicado detectado'}
    >
      <Icon name="alert" size={11} /> Duplicado
    </span>
  );
}

// ── Main component ───────────────────────────────────────────────────────────

export function BankStatementReviewPage() {
  const { importId } = useParams<{ importId: string }>();
  const navigate = useNavigate();
  const numericId = Number(importId);

  const [data, setData] = useState<ImportReviewResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  // Selection: set of record IDs selected for confirmation (import)
  const [selectedIds, setSelectedIds] = useState<Set<number>>(new Set());

  // For income records: which member the money belongs to (recordId -> memberId).
  // Records not present here fall back to an equal split across account members.
  const [incomeRecipients, setIncomeRecipients] = useState<Record<number, number>>({});

  const fetchData = useCallback(async () => {
    if (isNaN(numericId)) {
      setError('ID de importación inválido');
      setLoading(false);
      return;
    }
    try {
      const result = await bankStatementImports.getReview(numericId);
      setData(result);
      // Pre-select non-duplicate pending records
      const preSelected = new Set(
        result.records
          .filter(r => r.status === 'Pending' && !r.isDuplicate)
          .map(r => r.id),
      );
      setSelectedIds(preSelected);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Error al cargar la revisión');
    } finally {
      setLoading(false);
    }
  }, [numericId]);

  useEffect(() => { fetchData(); }, [fetchData]);

  // ── Derived stats ────────────────────────────────────────────────────────────

  const defaultRecipientName = useMemo(() => {
    if (!data?.importedByMemberId) return null;
    return data.accountMembers.find(m => m.memberId === data.importedByMemberId)?.name ?? null;
  }, [data]);

  const defaultRecipientLabel = defaultRecipientName
    ? `${defaultRecipientName} (por defecto)`
    : 'Reparto igual (todos)';

  const stats = useMemo(() => {
    if (!data) return { total: 0, duplicates: 0, pending: 0, selected: 0, totalAmount: 0 };
    const total = data.records.length;
    const duplicates = data.records.filter(r => r.isDuplicate).length;
    const pending = data.records.filter(r => r.status === 'Pending').length;
    const selected = [...selectedIds].length;
    const totalAmount = data.records
      .filter(r => selectedIds.has(r.id))
      .reduce((sum, r) => sum + r.amount, 0);
    return { total, duplicates, pending, selected, totalAmount };
  }, [data, selectedIds]);

  // ── Selection handlers ───────────────────────────────────────────────────────

  const toggleRecord = (id: number) => {
    setSelectedIds(prev => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const setIncomeRecipient = (recordId: number, memberId: number | '') => {
    setIncomeRecipients(prev => {
      const next = { ...prev };
      if (memberId === '') delete next[recordId];
      else next[recordId] = memberId;
      return next;
    });
  };

  const selectAll = () => {
    if (!data) return;
    setSelectedIds(new Set(data.records.filter(r => r.status === 'Pending').map(r => r.id)));
  };

  const deselectAll = () => {
    setSelectedIds(new Set());
  };

  const selectNonDuplicates = () => {
    if (!data) return;
    setSelectedIds(new Set(
      data.records.filter(r => r.status === 'Pending' && !r.isDuplicate).map(r => r.id),
    ));
  };

  const allPendingSelected = data
    ? data.records.filter(r => r.status === 'Pending').every(r => selectedIds.has(r.id)) &&
      data.records.filter(r => r.status === 'Pending').length > 0
    : false;

  const handleHeaderCheckbox = () => {
    if (allPendingSelected) deselectAll();
    else selectAll();
  };

  // ── Confirm handler ──────────────────────────────────────────────────────────

  const handleConfirm = async () => {
    if (!data) return;

    const confirmedRecordIds = [...selectedIds];
    const rejectedRecordIds = data.records
      .filter(r => r.status === 'Pending' && !selectedIds.has(r.id))
      .map(r => r.id);

    const incomeRecipientMemberIds: Record<number, number> = Object.fromEntries(
      Object.entries(incomeRecipients).filter(([recordId]) => selectedIds.has(Number(recordId))),
    );

    setConfirming(true);
    try {
      const result = await bankStatementImports.confirm(numericId, {
        confirmedRecordIds,
        rejectedRecordIds,
        incomeRecipientMemberIds,
      });
      toast.success(
        `Importación completada: ${result.ticketsCreated} tickets creados, ${result.duplicatesSkipped} duplicados omitidos, ${result.rejected} rechazados`,
        { duration: 5000 },
      );
      navigate('/banks');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al confirmar importación');
    } finally {
      setConfirming(false);
    }
  };

  // ── Render ───────────────────────────────────────────────────────────────────

  if (loading) return <div className="page-loading">Cargando revisión...</div>;

  if (error) {
    return (
      <div className="page">
        <PageHeader breadcrumb={[{ label: 'Bancos', route: '/banks' }, { label: 'Error' }]} />
        <div style={{ padding: 32, textAlign: 'center' }}>
          <p style={{ color: 'var(--ink-3)' }}>{error}</p>
          <button className="btn btn-secondary" style={{ marginTop: 12 }} onClick={() => navigate('/banks')}>
            Volver a Bancos
          </button>
        </div>
      </div>
    );
  }

  if (!data) return null;

  const breadcrumb = [
    { label: 'Bancos', route: '/banks' },
    { label: `Revisar extracto — ${data.bankName}` },
  ];

  return (
    <div className="page">
      <PageHeader
        breadcrumb={breadcrumb}
        title={`Extracto: ${data.bankName}${data.accountNumber ? ` (${data.accountNumber})` : ''}`}
      />

      {/* Summary bar */}
      <div style={{
        display: 'flex',
        gap: 16,
        flexWrap: 'wrap',
        padding: '12px 0',
        borderBottom: '1px solid var(--line)',
        marginBottom: 12,
      }}>
        <SummaryCard label="Total registros" value={String(stats.total)} />
        <SummaryCard label="Duplicados" value={String(stats.duplicates)} accent={stats.duplicates > 0} />
        <SummaryCard label="Seleccionados" value={String(stats.selected)} />
        <SummaryCard label="Importe seleccionado" value={formatCurrency(stats.totalAmount)} />
        <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 13, color: 'var(--ink-3)' }}>
          <Icon name="users" size={13} />
          <span>Reparto de gastos entre: {data.accountMembers.map(m => m.name).join(', ')}</span>
        </div>
        {defaultRecipientName && (
          <div style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 13, color: 'var(--ink-3)' }}>
            <Icon name="trendingUp" size={13} />
            <span>Ingresos sin asignar → <strong>{defaultRecipientName}</strong> (quien importó el extracto)</span>
          </div>
        )}
      </div>

      {/* Selection toolbar */}
      <div className="toolbar" style={{ marginBottom: 8 }}>
        <button className="btn btn-ghost btn-sm" onClick={selectAll}>Seleccionar todos</button>
        <button className="btn btn-ghost btn-sm" onClick={selectNonDuplicates}>Sin duplicados</button>
        <button className="btn btn-ghost btn-sm" onClick={deselectAll}>Deseleccionar</button>
        <div className="toolbar-spacer" />
        <button
          className="btn btn-primary btn-sm"
          onClick={handleConfirm}
          disabled={confirming || selectedIds.size === 0}
        >
          {confirming ? 'Confirmando...' : `Confirmar importación (${selectedIds.size})`}
        </button>
      </div>

      {/* Records table */}
      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th style={{ width: 40 }}>
                <input
                  type="checkbox"
                  checked={allPendingSelected}
                  onChange={handleHeaderCheckbox}
                  title={allPendingSelected ? 'Deseleccionar todos' : 'Seleccionar todos'}
                />
              </th>
              <th>Fecha</th>
              <th>Descripción</th>
              <th style={{ textAlign: 'right' }}>Importe</th>
              <th style={{ textAlign: 'right' }}>Saldo</th>
              <th>Estado</th>
              <th>Duplicado</th>
              <th>Ingreso — a quién pertenece</th>
            </tr>
          </thead>
          <tbody>
            {data.records.length === 0 ? (
              <tr>
                <td colSpan={8}>
                  <EmptyState icon="fileText" title="No hay registros en este extracto" />
                </td>
              </tr>
            ) : (
              data.records.map(record => {
                const isPending = record.status === 'Pending';
                const isSelected = selectedIds.has(record.id);
                return (
                  <tr
                    key={record.id}
                    style={record.isDuplicate && !isSelected ? { opacity: 0.6 } : undefined}
                  >
                    <td>
                      <input
                        type="checkbox"
                        checked={isSelected}
                        onChange={() => toggleRecord(record.id)}
                        disabled={!isPending}
                        title={!isPending ? `Estado: ${record.status}` : undefined}
                      />
                    </td>
                    <td className="cell-muted" style={{ whiteSpace: 'nowrap' }}>
                      {formatDate(record.transactionDate)}
                    </td>
                    <td className="cell-strong" style={{ maxWidth: 300, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                      {record.description || '—'}
                    </td>
                    <td style={{ textAlign: 'right', fontFamily: 'var(--font-mono)', whiteSpace: 'nowrap' }}>
                      <span style={{ color: record.isIncome ? 'var(--color-success)' : 'var(--accent)' }}>
                        {record.isIncome ? '+' : ''}{formatCurrency(record.amount)}
                      </span>
                    </td>
                    <td className="cell-muted" style={{ textAlign: 'right', fontFamily: 'var(--font-mono)', whiteSpace: 'nowrap' }}>
                      {record.balance != null ? formatCurrency(record.balance) : '—'}
                    </td>
                    <td><StatusBadge status={record.status} /></td>
                    <td><DuplicateBadge record={record} /></td>
                    <td>
                      {record.isIncome && isPending && (
                        <select
                          className="select"
                          style={{ fontSize: 12, padding: '3px 6px' }}
                          value={incomeRecipients[record.id] ?? ''}
                          onChange={e => setIncomeRecipient(record.id, e.target.value ? Number(e.target.value) : '')}
                        >
                          <option value="">{defaultRecipientLabel}</option>
                          {data.accountMembers.map(m => (
                            <option key={m.memberId} value={m.memberId}>{m.name}</option>
                          ))}
                        </select>
                      )}
                    </td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>
    </div>
  );
}

// ── Helpers ──────────────────────────────────────────────────────────────────

function SummaryCard({ label, value, accent }: { label: string; value: string; accent?: boolean }) {
  return (
    <div style={{
      display: 'flex',
      flexDirection: 'column',
      gap: 2,
      padding: '0 12px',
      borderRight: '1px solid var(--line)',
    }}>
      <span style={{ fontSize: 11, color: 'var(--ink-3)', textTransform: 'uppercase', letterSpacing: 0.5 }}>{label}</span>
      <span style={{
        fontSize: 16,
        fontWeight: 600,
        color: accent ? 'var(--accent)' : 'var(--ink-1)',
      }}>
        {value}
      </span>
    </div>
  );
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
  try {
    const date = new Date(normalizeTimestamp(dateStr));
    return date.toLocaleDateString('es-ES', { day: '2-digit', month: '2-digit', year: 'numeric' });
  } catch {
    return dateStr;
  }
}

function formatCurrency(amount: number): string {
  return new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'EUR' }).format(amount);
}
