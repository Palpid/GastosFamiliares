/**
 * EmptyState — shared empty-state visual (icon + title + optional description/CTA).
 * Replaces plain gray "no data" text across the app with an icon-led, designed state.
 *
 * `variant="compact"` renders the lighter widget-level treatment (icon + a single line
 * of text, no title/description split, no CTA) for small dashboard/chart surfaces.
 */

import Icon, { type IconName } from './Icon';

interface EmptyStateAction {
  label: string;
  onClick: () => void;
}

interface EmptyStateProps {
  icon: IconName;
  title: string;
  description?: string;
  action?: EmptyStateAction;
  variant?: 'default' | 'compact';
}

export default function EmptyState({ icon, title, description, action, variant = 'default' }: EmptyStateProps) {
  if (variant === 'compact') {
    return (
      <div className="widget-empty">
        <Icon name={icon} size={16} />
        <span>{title}</span>
      </div>
    );
  }

  return (
    <div className="empty">
      <div className="empty-icon">
        <Icon name={icon} size={30} />
      </div>
      <p className="empty-title">{title}</p>
      {description && <p className="empty-description">{description}</p>}
      {action && (
        <button type="button" className="btn btn-primary btn-sm empty-action" onClick={action.onClick}>
          {action.label}
        </button>
      )}
    </div>
  );
}
