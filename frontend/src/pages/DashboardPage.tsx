import { useState, useEffect, useCallback } from 'react';
import { DndContext, closestCenter, PointerSensor, useSensor, useSensors, type DragEndEvent } from '@dnd-kit/core';
import { SortableContext, useSortable, rectSortingStrategy, arrayMove } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import toast from 'react-hot-toast';
import PeriodSelector from '../components/PeriodSelector';
import { dashboard } from '../api/client';
import type { DashboardSummaryResponse } from '../api/types';
import KpiWidget from '../widgets/KpiWidget';
import CategoryBreakdownWidget from '../widgets/CategoryBreakdownWidget';
import MemberSplitWidget from '../widgets/MemberSplitWidget';
import TopProductsWidget from '../widgets/TopProductsWidget';
import TemporalEvolutionWidget from '../widgets/TemporalEvolutionWidget';
import PendingTicketsWidget from '../widgets/PendingTicketsWidget';

// ===== Widget IDs =====
type WidgetId =
  | 'kpi'
  | 'pending'
  | 'categoryBreakdown'
  | 'memberSplit'
  | 'temporalEvolution'
  | 'topProducts';

const WIDGET_SPANS: Record<WidgetId, number> = {
  kpi: 4,
  pending: 2,
  categoryBreakdown: 1,
  memberSplit: 1,
  temporalEvolution: 4,
  topProducts: 2,
};

const DEFAULT_LAYOUT: WidgetId[] = [
  'kpi',
  'pending',
  'categoryBreakdown',
  'memberSplit',
  'temporalEvolution',
  'topProducts',
];

const STORAGE_KEY = 'gf_dashboard_layout';

function loadLayout(): WidgetId[] {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const parsed: WidgetId[] = JSON.parse(stored);
      if (Array.isArray(parsed) && parsed.length > 0) {
        return parsed;
      }
    }
  } catch {
    // ignore parse errors
  }
  return DEFAULT_LAYOUT;
}

function saveLayout(widgets: WidgetId[]): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(widgets));
  } catch {
    // ignore storage errors
  }
}

// ===== Sortable Widget Wrapper =====
interface SortableWidgetProps {
  widgetId: WidgetId;
  editing: boolean;
  /** T02 (051): da prioridad visual (borde + título en --accent) al widget más accionable,
      solo cuando hay un dato real que lo justifique — no es decoración permanente. */
  priority?: boolean;
  onRemove: (id: WidgetId) => void;
  children: React.ReactNode;
}

function SortableWidget({ widgetId, editing, priority, onRemove, children }: SortableWidgetProps) {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: widgetId });

  const style: React.CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? 0.6 : 1,
  };

  const span = WIDGET_SPANS[widgetId] ?? 1;
  const spanClass = span === 2 ? 'widget-w2' : span >= 4 ? 'widget-w4' : '';

  return (
    <div
      ref={setNodeRef}
      style={style}
      className={`widget ${spanClass} ${editing ? 'widget-editing' : ''} ${priority ? 'widget-priority' : ''}`.trim()}
      {...attributes}
    >
      {editing && (
        <div className="widget-drag-handle" {...listeners}>
          ⠿
        </div>
      )}
      {editing && (
        <button
          className="widget-remove-btn"
          onClick={() => onRemove(widgetId)}
          title="Eliminar widget"
          aria-label="Eliminar widget"
        >
          ✕
        </button>
      )}
      {children}
    </div>
  );
}

// ===== Dashboard Page =====
function getDefaultPeriod() {
  const now = new Date();
  const year = now.getFullYear();
  const month = now.getMonth();
  const fromDate = `${year}-${String(month + 1).padStart(2, '0')}-01`;
  const lastDay = new Date(year, month + 1, 0).getDate();
  const toDate = `${year}-${String(month + 1).padStart(2, '0')}-${String(lastDay).padStart(2, '0')}`;
  return { fromDate, toDate };
}

export default function DashboardPage() {
  const [period, setPeriod] = useState(() => getDefaultPeriod());
  const [data, setData] = useState<DashboardSummaryResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [editing, setEditing] = useState(false);
  const [widgets, setWidgets] = useState(() => loadLayout());
  const [removedWidgets, setRemovedWidgets] = useState<Set<WidgetId>>(new Set());

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } })
  );

  // Fetch dashboard data
  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setError(null);

    dashboard.getSummary(period.fromDate, period.toDate)
      .then(response => {
        if (!cancelled) {
          setData(response);
          setLoading(false);
        }
      })
      .catch(err => {
        if (!cancelled) {
          setError(err.message || 'Error al cargar el dashboard');
          setLoading(false);
          toast.error('Error al cargar el dashboard');
        }
      });

    return () => { cancelled = true; };
  }, [period.fromDate, period.toDate]);

  // Drag end handler
  const handleDragEnd = useCallback((event: DragEndEvent) => {
    const { active, over } = event;
    if (over && active.id !== over.id) {
      setWidgets(prev => {
        const oldIndex = prev.findIndex(w => w === active.id);
        const newIndex = prev.findIndex(w => w === over.id);
        const next = arrayMove(prev, oldIndex, newIndex);
        saveLayout(next);
        return next;
      });
    }
  }, []);

  // Remove widget
  const handleRemoveWidget = useCallback((id: WidgetId) => {
    setRemovedWidgets(prev => new Set(prev).add(id));
  }, []);

  // Toggle edit mode
  const toggleEditing = useCallback(() => {
    setEditing(prev => !prev);
    if (editing) {
      // Exiting edit mode — save current visible widgets
      saveLayout(widgets.filter(w => !removedWidgets.has(w)));
    }
  }, [editing, widgets, removedWidgets]);

  // Reset layout
  const handleReset = useCallback(() => {
    setWidgets(DEFAULT_LAYOUT);
    setRemovedWidgets(new Set());
    localStorage.removeItem(STORAGE_KEY);
  }, []);

  const visibleWidgets = widgets.filter(w => !removedWidgets.has(w));

  // Render a specific widget
  const renderWidget = (id: WidgetId) => {
    switch (id) {
      case 'kpi':
        return <KpiWidget data={data} loading={loading} error={error} />;
      case 'pending':
        return (
          <PendingTicketsWidget
            fromDate={period.fromDate}
            toDate={period.toDate}
            pendingCount={data?.pendingCount ?? 0}
          />
        );
      case 'categoryBreakdown':
        return <CategoryBreakdownWidget data={data?.categoryBreakdown ?? []} loading={loading} error={error} />;
      case 'memberSplit':
        return <MemberSplitWidget data={data?.memberSplits ?? []} loading={loading} error={error} />;
      case 'temporalEvolution':
        return <TemporalEvolutionWidget data={data?.temporalEvolution ?? []} loading={loading} error={error} />;
      case 'topProducts':
        return <TopProductsWidget data={data?.topProducts ?? []} loading={loading} error={error} />;
      default:
        return null;
    }
  };

  return (
    <>
      <div className="page-header">
        <h1 className="page-title">Dashboard</h1>
        <PeriodSelector
          fromDate={period.fromDate}
          toDate={period.toDate}
          onChange={(fromDate, toDate) => setPeriod({ fromDate, toDate })}
        />
        <div style={{ marginLeft: 'auto', display: 'flex', gap: 8 }}>
          {editing && (
            <button className="btn btn-sm btn-secondary" onClick={handleReset}>
              Restablecer
            </button>
          )}
          <button
            className={`btn btn-sm ${editing ? 'btn-primary' : 'btn-secondary'}`}
            onClick={toggleEditing}
          >
            {editing ? 'Guardar' : 'Personalizar'}
          </button>
        </div>
      </div>
      <div className="page-content">
        <DndContext
          sensors={sensors}
          collisionDetection={closestCenter}
          onDragEnd={handleDragEnd}
        >
          <SortableContext items={visibleWidgets} strategy={rectSortingStrategy}>
            <div className={`dashboard-grid ${editing ? 'dashboard-grid--editing' : ''}`}>
              {visibleWidgets.map(widgetId => (
                <SortableWidget
                  key={widgetId}
                  widgetId={widgetId}
                  editing={editing}
                  priority={widgetId === 'pending' && (data?.pendingCount ?? 0) > 0}
                  onRemove={handleRemoveWidget}
                >
                  {renderWidget(widgetId)}
                </SortableWidget>
              ))}
            </div>
          </SortableContext>
        </DndContext>
      </div>
    </>
  );
}
