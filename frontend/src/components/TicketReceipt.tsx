/**
 * TicketReceipt — CSS-only receipt card component.
 * Renders the dashed-border receipt lookalike from the prototype.
 * Uses .ticket-image CSS class from styles.css.
 */

interface ReceiptLine {
  text: string;
  qty: number;
  unit?: string;
  total: number;
}

interface TicketReceiptProps {
  provider?: string;
  location?: string;
  address?: string;
  date: string;
  time: string;
  ticketNum?: string;
  cashier?: string;
  lines: ReceiptLine[];
  taxBase: number;
  vatTotal: number;
  total: number;
  isIncome?: boolean;
}

export default function TicketReceipt({
  provider,
  location,
  address,
  date,
  time,
  ticketNum,
  cashier,
  lines,
  taxBase,
  vatTotal,
  total,
  isIncome = false,
}: TicketReceiptProps) {
  // Fallback lines when no real lines provided
  const displayLines =
    lines.length > 0
      ? lines.slice(0, 12)
      : [
          { text: 'PRODUCTO 1', qty: 1, total: total * 0.4 },
          { text: 'PRODUCTO 2', qty: 2, total: total * 0.35 },
          { text: 'PRODUCTO 3', qty: 1, total: total * 0.25 },
        ];

  const hasOverflow = lines.length > 12;

  return (
    <div className="ticket-image" style={{ paddingTop: 22, paddingBottom: 22 }}>
      {/* Provider name */}
      <div
        style={{
          textAlign: 'center',
          fontWeight: 700,
          fontSize: 13,
          letterSpacing: '0.05em',
          marginBottom: 4,
        }}
      >
        {(provider || 'GASTO MANUAL').toUpperCase()}
      </div>

      {/* Location */}
      {location && (
        <div style={{ textAlign: 'center', fontSize: 10, marginBottom: 2 }}>{location}</div>
      )}
      {address && (
        <div style={{ textAlign: 'center', fontSize: 9.5, color: '#5e564b', marginBottom: 8 }}>
          {address}
        </div>
      )}

      {/* Date / Time separator */}
      <div
        style={{
          borderTop: '1px dashed #b8a890',
          borderBottom: '1px dashed #b8a890',
          padding: '6px 0',
          display: 'flex',
          justifyContent: 'space-between',
          fontSize: 10,
        }}
      >
        <span>{date}</span>
        <span>{time}</span>
      </div>

      {/* Ticket number */}
      {ticketNum && (
        <div style={{ fontSize: 9.5, color: '#5e564b', padding: '4px 0' }}>
          Ticket: {ticketNum}
          {cashier && ` · ${cashier}`}
        </div>
      )}

      {/* Product lines */}
      <div style={{ marginTop: 8, marginBottom: 8 }}>
        {displayLines.map((l, i) => (
          <div
            key={i}
            style={{
              display: 'flex',
              justifyContent: 'space-between',
              fontSize: 10,
              padding: '1px 0',
            }}
          >
            <span
              style={{
                flex: 1,
                overflow: 'hidden',
                textOverflow: 'ellipsis',
                whiteSpace: 'nowrap',
                paddingRight: 8,
              }}
            >
              {l.qty > 1 && (
                <span style={{ color: '#5e564b' }}>
                  {l.qty}
                  {l.unit && l.unit !== 'U.' ? l.unit : ''}
                  {'× '}
                </span>
              )}
              {l.text}
            </span>
            <span style={{ fontVariantNumeric: 'tabular-nums' }}>{l.total.toFixed(2)}</span>
          </div>
        ))}
        {hasOverflow && (
          <div style={{ fontSize: 9, color: '#5e564b', textAlign: 'center', marginTop: 4 }}>
            ... +{lines.length - 12} líneas
          </div>
        )}
      </div>

      {/* Totals */}
      <div style={{ borderTop: '1px dashed #b8a890', paddingTop: 6, fontSize: 10 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
          <span>Base</span>
          <span>{taxBase.toFixed(2)}</span>
        </div>
        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
          <span>IVA</span>
          <span>{vatTotal.toFixed(2)}</span>
        </div>
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            fontWeight: 700,
            fontSize: 12,
            marginTop: 4,
            borderTop: '1px solid #2a2522',
            paddingTop: 4,
            color: isIncome ? 'var(--color-success)' : undefined,
          }}
        >
          <span>TOTAL EUR</span>
          <span>{isIncome ? '+' : ''}{total.toFixed(2)}</span>
        </div>
      </div>

      {/* Footer */}
      <div style={{ marginTop: 14, textAlign: 'center', fontSize: 9, color: '#5e564b' }}>
        ¡Gracias por su compra!
      </div>

      {/* Barcode simulation */}
      <div
        style={{
          marginTop: 8,
          height: 28,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
          gap: 1,
        }}
      >
        {Array.from({ length: 40 }, (_, i) => (
          <div
            key={i}
            style={{
              width: i % 3 === 0 ? 2 : 1,
              height: 24,
              background: '#1f1b16',
            }}
          />
        ))}
      </div>
    </div>
  );
}
