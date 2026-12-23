/**
 * StatusBadge — reusable badge for ticket processing/validation statuses.
 * Uses .badge + .badge-dot + status-specific CSS classes from styles.css.
 */

const STATUS_MAP: Record<string, { cssClass: string; label: string }> = {
  // Validation statuses
  Pending:    { cssClass: 'badge-warn',     label: 'Pendiente' },
  Valid:      { cssClass: 'badge-ok',       label: 'Válido' },
  Invalid:    { cssClass: 'badge-danger',   label: 'Inválido' },
  NeedsReview:{ cssClass: 'badge-neutral',  label: 'Revisión' },
  // Processing statuses
  Processing: { cssClass: 'badge-info',     label: 'Procesando' },
  Completed:  { cssClass: 'badge-ok',       label: 'Completado' },
  Failed:     { cssClass: 'badge-danger',   label: 'Error' },
  Duplicate:  { cssClass: 'badge-duplicate',label: 'Duplicado' },
};

interface StatusBadgeProps {
  status: string;
  className?: string;
}

export default function StatusBadge({ status, className = '' }: StatusBadgeProps) {
  const mapping = STATUS_MAP[status] ?? { cssClass: 'badge-neutral', label: status };

  return (
    <span className={`badge ${mapping.cssClass} ${className}`.trim()}>
      <span className="badge-dot" />
      {mapping.label}
    </span>
  );
}
