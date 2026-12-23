import { useState, useEffect } from 'react';
import { useNavigate, Link } from 'react-router-dom';
import { tickets } from '../api/client';
import type { TicketResponse } from '../api/types';
import StatusBadge from '../components/StatusBadge';
import EmptyState from '../components/EmptyState';

interface PendingTicketsWidgetProps {
  fromDate: string;
  toDate: string;
  pendingCount: number;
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
  const d = new Date(normalizeTimestamp(dateStr));
  return d.toLocaleDateString('es-ES', { day: 'numeric', month: 'short' });
}

function formatCurrency(value: number): string {
  return value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });
}

export default function PendingTicketsWidget({ fromDate, toDate, pendingCount }: PendingTicketsWidgetProps) {
  const navigate = useNavigate();
  const [pending, setPending] = useState<TicketResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (pendingCount === 0) {
      setPending([]);
      setLoading(false);
      return;
    }

    let cancelled = false;
    setLoading(true);
    setError(null);

    tickets.getAll({ fromDate, toDate })
      .then(all => {
        if (cancelled) return;
        const filtered = all.filter(
          t => t.validationStatus === 'Pending' || t.processingStatus === 'Pending'
        );
        setPending(filtered.slice(0, 5));
        setLoading(false);
      })
      .catch(err => {
        if (cancelled) return;
        setError(err.message || 'Error al cargar tickets');
        setLoading(false);
      });

    return () => { cancelled = true; };
  }, [fromDate, toDate, pendingCount]);

  // Determine which status to show (prefer validation, then processing)
  const displayStatus = (t: TicketResponse): string => {
    if (t.validationStatus === 'Pending') return t.validationStatus;
    return t.processingStatus;
  };

  return (
    <div className="widget">
      <div className="widget-header">
        <span className="widget-title">Tickets Pendientes</span>
      </div>
      <div className="widget-body">
        {loading && (
          <div className="widget-loading">
            {Array.from({ length: 3 }).map((_, i) => (
              <div key={i} className="pending-ticket-row pending-ticket-row--skeleton">
                <span className="pending-ticket-badge-skeleton" />
                <span className="pending-ticket-desc-skeleton" />
                <span className="pending-ticket-date-skeleton" />
                <span className="pending-ticket-amount-skeleton" />
              </div>
            ))}
          </div>
        )}

        {!loading && error && (
          <div className="widget-error">{error}</div>
        )}

        {!loading && !error && pending.length === 0 && (
          <EmptyState variant="compact" icon="receipt" title="No hay tickets pendientes" />
        )}

        {!loading && !error && pending.length > 0 && (
          <>
            <ul className="pending-tickets-list">
              {pending.map(t => (
                <li
                  key={t.id}
                  className="pending-ticket-row"
                  onClick={() => navigate(`/tickets/${t.id}`)}
                  role="button"
                  tabIndex={0}
                  onKeyDown={e => { if (e.key === 'Enter') navigate(`/tickets/${t.id}`); }}
                >
                  <StatusBadge status={displayStatus(t)} />
                  <span className="pending-ticket-desc">
                    {t.description || 'Ticket sin proveedor'}
                  </span>
                  <span className="pending-ticket-date">
                    {formatDate(t.ticketDate)}
                  </span>
                  <span className="pending-ticket-amount">
                    {formatCurrency(t.total)}
                  </span>
                </li>
              ))}
            </ul>
            <Link to="/tickets?status=Pending" className="pending-tickets-view-all">
              Ver todos →
            </Link>
          </>
        )}
      </div>
    </div>
  );
}
