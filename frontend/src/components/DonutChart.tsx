import { useId, useMemo } from 'react';

export interface DonutSegment {
  label: string;
  value: number;
  color: string;
}

export interface DonutChartProps {
  segments: DonutSegment[];
  centerLabel?: string;
  centerValue?: string;
  size?: number;
  strokeWidth?: number;
  showLegend?: boolean;
  formatValue?: (value: number) => string;
  className?: string;
}

const defaultFormatValue = (value: number): string =>
  value.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' });

export function DonutChart({
  segments,
  centerLabel,
  centerValue,
  size = 180,
  strokeWidth = 28,
  showLegend = true,
  formatValue = defaultFormatValue,
  className,
}: DonutChartProps) {
  const uid = useId();
  const safeId = uid.replace(/:/g, '_');

  const total = useMemo(
    () => segments.reduce((sum, s) => sum + Math.max(0, s.value), 0),
    [segments],
  );

  const radius = (size - strokeWidth) / 2;
  const circumference = 2 * Math.PI * radius;
  const center = size / 2;

  const isEmpty = segments.length === 0 || total === 0;
  const isSingle = segments.length === 1 && total > 0;

  // Build arc data for segments
  const arcs = useMemo(() => {
    if (total === 0) return [];

    const gapPx = isSingle ? 0 : 2;
    let offset = 0;

    return segments.map((seg) => {
      const rawDash = (Math.max(0, seg.value) / total) * circumference;
      const dash = Math.max(0, rawDash - gapPx);
      const dashOffset = -offset;

      offset += rawDash;

      return {
        ...seg,
        dash,
        dashOffset,
        percentage: total > 0 ? (seg.value / total) * 100 : 0,
      };
    });
  }, [segments, total, circumference, isSingle]);

  const displayCenterValue = centerValue ?? (total > 0 ? formatValue(total) : '—');

  return (
    <div className={className} style={{ display: 'flex', flexDirection: 'column', gap: 12 }}>
      <svg
        viewBox={`0 0 ${size} ${size}`}
        width={size}
        height={size}
        style={{ display: 'block', margin: '0 auto' }}
      >
        {/* Background track */}
        <circle
          cx={center}
          cy={center}
          r={radius}
          fill="none"
          stroke="var(--bg-sunken)"
          strokeWidth={strokeWidth}
        />

        {/* Empty state */}
        {isEmpty && (
          <text
            x={center}
            y={center}
            textAnchor="middle"
            dominantBaseline="central"
            fill="var(--ink-3)"
            fontSize={13}
            fontFamily="var(--font-sans)"
          >
            Sin datos
          </text>
        )}

        {/* Arc segments */}
        {arcs.map((arc, i) => (
          <circle
            key={`${safeId}-seg-${i}`}
            cx={center}
            cy={center}
            r={radius}
            fill="none"
            stroke={arc.color}
            strokeWidth={strokeWidth}
            strokeDasharray={`${arc.dash} ${circumference - arc.dash}`}
            strokeDashoffset={arc.dashOffset}
            strokeLinecap="butt"
            transform={`rotate(-90 ${center} ${center})`}
            style={{ transition: 'stroke-dasharray 0.4s ease, stroke-dashoffset 0.4s ease' }}
          />
        ))}

        {/* Center text */}
        {!isEmpty && (
          <>
            <text
              x={center}
              y={center - 6}
              textAnchor="middle"
              dominantBaseline="central"
              fill="var(--ink-1)"
              fontSize={20}
              fontWeight={500}
              fontFamily="var(--font-display)"
            >
              {displayCenterValue}
            </text>
            {centerLabel && (
              <text
                x={center}
                y={center + 14}
                textAnchor="middle"
                dominantBaseline="central"
                fill="var(--ink-3)"
                fontSize={11}
                fontFamily="var(--font-sans)"
              >
                {centerLabel}
              </text>
            )}
          </>
        )}
      </svg>

      {/* Legend */}
      {showLegend && arcs.length > 0 && (
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '6px 14px', justifyContent: 'center' }}>
          {arcs.map((arc, i) => (
            <div
              key={`${safeId}-legend-${i}`}
              style={{
                display: 'flex',
                alignItems: 'center',
                gap: 6,
                fontSize: 12,
                color: 'var(--ink-2)',
                whiteSpace: 'nowrap',
              }}
            >
              <span
                style={{
                  width: 8,
                  height: 8,
                  borderRadius: '50%',
                  background: arc.color,
                  flexShrink: 0,
                }}
              />
              <span>{arc.label}</span>
              <span style={{ color: 'var(--ink-3)', fontVariantNumeric: 'tabular-nums' }}>
                {formatValue(arc.value)}
              </span>
              <span style={{ color: 'var(--ink-4)', fontSize: 11 }}>
                {arc.percentage.toFixed(0)}%
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

export default DonutChart;
