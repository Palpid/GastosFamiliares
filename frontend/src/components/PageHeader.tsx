/**
 * PageHeader — breadcrumb + title + actions bar.
 * Uses .page-header, .breadcrumb, .breadcrumb-item, .breadcrumb-current,
 * .breadcrumb-sep, .page-title CSS classes from styles.css.
 */

import type { ReactNode } from 'react';
import { useNavigate } from 'react-router-dom';

export interface BreadcrumbItem {
  label: string;
  route?: string;
}

interface PageHeaderProps {
  breadcrumb?: BreadcrumbItem[];
  title?: string;
  actions?: ReactNode;
}

export default function PageHeader({ breadcrumb, title, actions }: PageHeaderProps) {
  const navigate = useNavigate();

  return (
    <header className="page-header">
      <div style={{ flex: 1, minWidth: 0 }}>
        {breadcrumb && breadcrumb.length > 0 && (
          <div className="breadcrumb">
            {breadcrumb.map((b, i) => (
              <span key={i}>
                {i > 0 && <span className="breadcrumb-sep">/</span>}
                {b.route ? (
                  <a
                    className="breadcrumb-item"
                    onClick={() => navigate(b.route!)}
                    style={{ cursor: 'pointer' }}
                  >
                    {b.label}
                  </a>
                ) : (
                  <span className={i === breadcrumb.length - 1 ? 'breadcrumb-current' : 'breadcrumb-item'}>
                    {b.label}
                  </span>
                )}
              </span>
            ))}
          </div>
        )}
        {title && <h1 className="page-title" style={{ marginTop: 4 }}>{title}</h1>}
      </div>
      {actions && <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>{actions}</div>}
    </header>
  );
}
