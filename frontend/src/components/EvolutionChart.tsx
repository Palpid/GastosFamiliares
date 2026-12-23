import { useId, useMemo } from 'react';
import Icon from './Icon';

export interface EvolutionDataPoint {
  label: string;
  value: number;
}

export interface EvolutionChartProps {
  data: EvolutionDataPoint[];
  height?: number;
  color?: string;
  showDots?: boolean;
  showGrid?: boolean;
  formatValue?: (value: number) => string;
  formatLabel?: (label: string) => string;
  className?: string;
}

const defaultFormatValue = (value: number): string =>
  value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });

const defaultFormatLabel = (label: string): string => {
  // Expect ISO date "YYYY-MM-DD" → "d/M"
  if (/^\d{4}-\d{2}-\d{2}$/.test(label)) {
    const d = new Date(label + 'T00:00:00');
    return `${d.getDate()}/${d.getMonth() + 1}`;
  }
  return label;
};

export function EvolutionChart({
  data,
  height = 200,
  color = 'var(--accent)',
  showDots = true,
  showGrid = true,
  formatValue = defaultFormatValue,
  formatLabel = defaultFormatLabel,
  className,
}: EvolutionChartProps) {
  const uid = useId();
  const safeId = uid.replace(/:/g, '_');

  const padding = useMemo(() => ({ top: 10, right: 10, bottom: 30, left: 50 }), []);

  const chartMetrics = useMemo(() => {
    const n = data.length;
    if (n === 0) return null;

    const svgWidth = 500;
    const plotHeight = height - padding.top - padding.bottom;

    const values = data.map(d => d.value);
    const minVal = Math.min(...values, 0);
    const maxVal = Math.max(...values);
    const range = maxVal - minVal || 1;

    const yScale = (v: number) =>
      padding.top + plotHeight - ((v - minVal) / range) * plotHeight;

    // Y-axis ticks (4-5 ticks). Computed before `leftPadding` below so the padding can be sized
    // to the actual label text (e.g. "1.234,56 €") instead of the fixed `padding.left` default,
    // which was too narrow for 4-digit amounts and clipped the leading digit against the SVG
    // viewBox's left edge (confirmed bug, T02 collateral finding — fixed here in T03/051: the
    // clip is a viewBox user-space issue, reproducible at any render width, not mobile-only).
    const tickCount = 4;
    const rawTicks: { value: number; label: string }[] = [];
    for (let i = 0; i <= tickCount; i++) {
      const val = minVal + (range * i) / tickCount;
      rawTicks.push({ value: val, label: formatValue(Math.round(val * 100) / 100) });
    }
    const maxLabelLen = Math.max(...rawTicks.map(t => t.label.length));
    // ~6px/char at fontSize 10 (safe upper-bound estimate for the sans font) + the 6px gap the
    // labels are drawn at (`padding.left - 6`, textAnchor="end") + a small margin.
    const leftPadding = Math.max(padding.left, maxLabelLen * 6 + 16);

    const plotWidth = svgWidth - leftPadding - padding.right;

    const xStep = n > 1 ? plotWidth / (n - 1) : 0;

    const points = data.map((d, i) => ({
      x: leftPadding + (n > 1 ? i * xStep : plotWidth / 2),
      y: yScale(d.value),
      label: d.label,
      value: d.value,
    }));

    const ticks = rawTicks.map(t => ({ y: yScale(t.value), label: t.label }));

    // Índice del valor histórico más alto, para destacarlo con una etiqueta numérica
    // (junto con el punto actual/último) en lugar de etiquetar todos los puntos.
    const maxIdx = points.reduce((best, p, i) => (p.value > points[best].value ? i : best), 0);

    // Line path
    const linePath = points
      .map((p, i) => `${i === 0 ? 'M' : 'L'} ${p.x.toFixed(2)},${p.y.toFixed(2)}`)
      .join(' ');

    // Area path (closed to bottom)
    const areaPath =
      n > 1
        ? `${linePath} L ${points[n - 1].x.toFixed(2)},${(padding.top + plotHeight).toFixed(2)} L ${points[0].x.toFixed(2)},${(padding.top + plotHeight).toFixed(2)} Z`
        : '';

    return {
      svgWidth,
      plotWidth,
      plotHeight,
      points,
      ticks,
      linePath,
      areaPath,
      n,
      leftPadding,
      maxIdx,
    };
  }, [data, height, padding, formatValue]);

  // Empty state
  if (!chartMetrics || chartMetrics.n === 0) {
    return (
      <div
        className={className}
        style={{
          height,
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'center',
          justifyContent: 'center',
          gap: 6,
          color: 'var(--ink-3)',
          fontSize: 13,
        }}
      >
        <Icon name="trendingUp" size={20} style={{ opacity: 0.5 }} />
        Sin datos
      </div>
    );
  }

  const { svgWidth, points, ticks, linePath, areaPath, n, leftPadding, maxIdx } = chartMetrics;
  const viewBox = `0 0 ${svgWidth} ${height}`;

  return (
    <div className={className}>
      <svg viewBox={viewBox} width="100%" height={height} style={{ display: 'block' }}>
        <defs>
          <linearGradient id={`grad-${safeId}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity={0.15} />
            <stop offset="100%" stopColor={color} stopOpacity={0.02} />
          </linearGradient>
        </defs>

        {/* Grid lines */}
        {showGrid &&
          ticks.map((tick, i) => (
            <line
              key={`grid-${safeId}-${i}`}
              x1={leftPadding}
              y1={tick.y}
              x2={svgWidth - padding.right}
              y2={tick.y}
              stroke="var(--line)"
              strokeDasharray="4 3"
              strokeWidth={0.5}
            />
          ))}

        {/* Y-axis tick labels */}
        {ticks.map((tick, i) => (
          <text
            key={`ytick-${safeId}-${i}`}
            x={leftPadding - 6}
            y={tick.y}
            textAnchor="end"
            dominantBaseline="central"
            fill="var(--ink-3)"
            fontSize={10}
            fontFamily="var(--font-sans)"
            style={{ fontVariantNumeric: 'tabular-nums' }}
          >
            {tick.label}
          </text>
        ))}

        {/* Area fill (only for 2+ points) */}
        {n > 1 && areaPath && (
          <path d={areaPath} fill={`url(#grad-${safeId})`} />
        )}

        {/* Line (only for 2+ points) */}
        {n > 1 && (
          <path
            d={linePath}
            fill="none"
            stroke={color}
            strokeWidth={2}
            strokeLinejoin="round"
            strokeLinecap="round"
            style={{ filter: `drop-shadow(0 2px 4px color-mix(in oklch, ${color} 35%, transparent))` }}
          />
        )}

        {/* X-axis labels */}
        {points.map((p, i) => {
          // Show labels at intervals if many data points
          const showLabel =
            n <= 12 ||
            i === 0 ||
            i === n - 1 ||
            i % Math.ceil(n / 10) === 0;
          if (!showLabel) return null;
          return (
            <text
              key={`xlabel-${safeId}-${i}`}
              x={p.x}
              y={height - 6}
              textAnchor="middle"
              fill="var(--ink-3)"
              fontSize={10}
              fontFamily="var(--font-sans)"
            >
              {formatLabel(p.label)}
            </text>
          );
        })}

        {/* Dots */}
        {showDots &&
          points.map((p, i) => (
            <circle
              key={`dot-${safeId}-${i}`}
              cx={p.x}
              cy={p.y}
              r={n > 20 ? 2.5 : 3.5}
              fill={color}
              stroke="var(--bg-elev)"
              strokeWidth={1.5}
              style={{ transition: 'r 0.15s ease' }}
            >
              <title>
                {formatLabel(p.label)}: {formatValue(p.value)}
              </title>
            </circle>
          ))}

        {/* Etiquetas numéricas destacadas: solo el punto actual y el pico histórico (si son
            distintos) llevan el valor escrito encima — el resto queda como puntos discretos
            con el valor disponible vía tooltip (<title> arriba). */}
        {points.map((p, i) => {
          const isLast = i === n - 1;
          const isPeak = i === maxIdx && i !== n - 1;
          if (!isLast && !isPeak) return null;
          return (
            <text
              key={`value-${safeId}-${i}`}
              x={p.x}
              y={p.y - (isLast ? 14 : 10)}
              textAnchor="middle"
              fill={isLast ? color : 'var(--ink-3)'}
              fontSize={isLast ? 13 : 10.5}
              fontWeight={600}
              fontFamily="var(--font-display)"
              style={{ fontVariantNumeric: 'tabular-nums' }}
            >
              {formatValue(p.value)}
            </text>
          );
        })}
      </svg>
    </div>
  );
}

export default EvolutionChart;
