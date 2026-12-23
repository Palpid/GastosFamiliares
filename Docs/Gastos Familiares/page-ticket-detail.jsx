// === Ticket Detail (the most critical screen) ===
const TicketDetail = ({ ticketId, onNavigate }) => {
  const ticket = TICKETS.find(t => t.id === ticketId) || TICKETS[0];
  const [splitOpen, setSplitOpen] = React.useState(true);
  const [splitMode, setSplitMode] = React.useState('pct');
  const [expense, setExpense] = React.useState(ticket.expense);
  const [contribution, setContribution] = React.useState(ticket.contribution);
  const [editingHeader, setEditingHeader] = React.useState(false);

  const prov = getProvider(ticket.providerId);
  const loc = getLocale(ticket.localId);
  const member = getMember(ticket.registeredBy);
  const lines = ticket.lines || [];

  const expSum = expense.reduce((a, e) => a + e.pct, 0);
  const contSum = contribution.reduce((a, c) => a + c.pct, 0);

  const idx = TICKETS.findIndex(t => t.id === ticket.id);
  const prev = TICKETS[idx - 1], next = TICKETS[idx + 1];

  return (
    <>
      <PageHeader
        breadcrumb={[
          { label: 'Tickets', route: 'tickets' },
          { label: prov?.name || 'Manual', route: 'tickets' },
          { label: fmtDate(ticket.date) },
        ]}
        actions={
          <>
            <div style={{ display: 'flex', gap: 2 }}>
              <button className="btn btn-secondary btn-icon" disabled={!prev} onClick={() => prev && onNavigate(`ticket/${prev.id}`)}><Icon name="chevronLeft" size={14} /></button>
              <button className="btn btn-secondary btn-icon" disabled={!next} onClick={() => next && onNavigate(`ticket/${next.id}`)}><Icon name="chevronRight" size={14} /></button>
            </div>
            <button className="btn btn-secondary"><Icon name="trash" size={14} /> Anular</button>
            {ticket.status !== 'validated' && <button className="btn btn-primary"><Icon name="check" size={14} /> Validar</button>}
          </>
        }
        onNavigate={onNavigate}
      />
      <div className="page-content">
        <div style={{ display: 'grid', gridTemplateColumns: '380px 1fr', gap: 20 }}>
          {/* Left: image */}
          <div style={{ position: 'sticky', top: 80, alignSelf: 'start' }}>
            <div className="card">
              <div className="card-header">
                <Icon name="fileImage" size={14} className="text-muted" />
                <span className="card-title">Imagen original</span>
                <div className="card-actions">
                  <button className="btn btn-ghost btn-sm btn-icon" title="Descargar"><Icon name="download" size={14} /></button>
                  <button className="btn btn-ghost btn-sm btn-icon" title="Ampliar"><Icon name="eye" size={14} /></button>
                </div>
              </div>
              <div style={{ padding: 14, background: 'var(--bg-sunken)' }}>
                <TicketReceipt ticket={ticket} prov={prov} loc={loc} lines={lines} />
              </div>
              <div style={{ padding: '10px 14px', borderTop: '1px solid var(--line)', display: 'flex', gap: 8, fontSize: 11.5, color: 'var(--ink-3)' }}>
                <Icon name="info" size={12} />
                Recibido por Telegram el {fmtDate(ticket.date)} a las {ticket.time}
              </div>
            </div>

            {ticket.confidence && (
              <div className="card" style={{ marginTop: 12 }}>
                <div className="card-body" style={{ padding: 14 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 6 }}>
                    <Icon name="sparkles" size={14} style={{ color: 'var(--accent)' }} />
                    <span className="font-medium text-sm">Confianza de lectura</span>
                    <span className="text-muted text-xs" style={{ marginLeft: 'auto' }}>{Math.round(ticket.confidence * 100)}%</span>
                  </div>
                  <div className="bar-track"><div className="bar-fill" style={{ width: `${ticket.confidence * 100}%`, background: ticket.confidence > 0.85 ? 'var(--ok)' : ticket.confidence > 0.6 ? 'var(--warn)' : 'var(--danger)' }}></div></div>
                  <div className="text-xs text-muted" style={{ marginTop: 8 }}>Procesado por OpenAI Vision</div>
                </div>
              </div>
            )}
          </div>

          {/* Right: data */}
          <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
            {/* Status banner */}
            {ticket.status === 'pending' && (
              <div style={{ padding: '12px 16px', background: 'var(--warn-bg)', borderRadius: 'var(--r-md)', display: 'flex', alignItems: 'center', gap: 10, fontSize: 13 }}>
                <Icon name="alert" size={16} style={{ color: 'var(--warn)' }} />
                <div style={{ flex: 1 }}>
                  <div className="font-medium" style={{ color: 'var(--warn)' }}>Pendiente de validación</div>
                  <div className="text-xs" style={{ color: 'var(--ink-2)', marginTop: 2 }}>Revisa la cabecera y las líneas antes de validar el ticket.</div>
                </div>
              </div>
            )}

            {/* Header card */}
            <div className="card">
              <div className="card-header">
                <span className="card-title">Cabecera del ticket</span>
                <div className="card-actions">
                  <StatusBadge status={ticket.status} />
                  <button className="btn btn-ghost btn-sm" onClick={() => setEditingHeader(!editingHeader)}><Icon name="edit" size={12} /> {editingHeader ? 'Hecho' : 'Editar'}</button>
                </div>
              </div>
              <div className="card-body">
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 14 }}>
                  <HeaderField label="Proveedor" value={prov?.name || '—'} editing={editingHeader} icon="shoppingCart" />
                  <HeaderField label="Local" value={loc?.name || '—'} editing={editingHeader} icon="mapPin" />
                  <HeaderField label="Fecha" value={fmtDate(ticket.date) + ' · ' + ticket.time} editing={editingHeader} icon="calendar" />
                  <HeaderField label="Nº ticket" value={ticket.ticketNum || '—'} editing={editingHeader} mono />
                  <HeaderField label="Cajero / Mesa" value={ticket.cashier || '—'} editing={editingHeader} />
                  <HeaderField label="Registrado por" value={member.name} editing={false} avatar={member} />
                  <HeaderField label="Base imponible" value={fmtEur(ticket.base)} editing={editingHeader} numeric />
                  <HeaderField label="IVA" value={fmtEur(ticket.vatTotal)} editing={editingHeader} numeric />
                  <HeaderField label="Total" value={fmtEur(ticket.total)} editing={editingHeader} numeric strong />
                </div>
              </div>
            </div>

            {/* Lines */}
            <div className="card">
              <div className="card-header">
                <span className="card-title">Líneas del ticket</span>
                <span className="text-muted text-xs">{lines.length} productos</span>
                <div className="card-actions">
                  <button className="btn btn-ghost btn-sm"><Icon name="plus" size={12} /> Añadir línea</button>
                </div>
              </div>
              <div style={{ overflowX: 'auto' }}>
                <table className="table" style={{ fontSize: 12.5 }}>
                  <thead>
                    <tr>
                      <th style={{ width: 18 }}></th>
                      <th>Texto leído</th>
                      <th>Artículo específico</th>
                      <th>Genérico</th>
                      <th>Categoría</th>
                      <th className="td-numeric">Cant.</th>
                      <th className="td-numeric">P.U.</th>
                      <th className="td-numeric">Total</th>
                      <th className="td-numeric">IVA</th>
                      <th></th>
                    </tr>
                  </thead>
                  <tbody>
                    {lines.length === 0 ? (
                      <tr><td colSpan="10" className="empty" style={{ padding: 28 }}>Sin líneas registradas</td></tr>
                    ) : lines.map(l => {
                      const gen = getGeneric(l.generic);
                      const cat = getCategory(l.category);
                      return (
                        <tr key={l.id}>
                          <td><span className={`conf-dot conf-${l.conf || 'high'}`}></span></td>
                          <td className="td-mono cell-muted" style={{ fontSize: 11 }}>{l.text}</td>
                          <td>{l.specific}</td>
                          <td>{gen ? <span className="chip">{gen.name}</span> : <span className="text-muted text-xs">—</span>}</td>
                          <td>{cat ? <span style={{ display: 'inline-flex', alignItems: 'center', gap: 5, fontSize: 12 }}><span style={{ width: 6, height: 6, borderRadius: 50, background: cat.color }}></span>{cat.name}</span> : '—'}</td>
                          <td className="td-numeric tabular">{l.qty}</td>
                          <td className="td-numeric tabular">{l.unit?.toFixed(2)}</td>
                          <td className="td-numeric tabular cell-strong">{fmtEur(l.total)}</td>
                          <td className="td-numeric text-muted text-xs">{l.vat}%</td>
                          <td><button className="btn btn-ghost btn-icon btn-sm"><Icon name="trash" size={12} /></button></td>
                        </tr>
                      );
                    })}
                  </tbody>
                  {lines.length > 0 && (
                    <tfoot>
                      <tr style={{ background: 'var(--bg-sunken)', fontWeight: 600 }}>
                        <td colSpan="7" style={{ textAlign: 'right', padding: '10px 14px' }}>Total ticket</td>
                        <td className="td-numeric tabular" style={{ padding: '10px 14px' }}>{fmtEur(ticket.total)}</td>
                        <td colSpan="2"></td>
                      </tr>
                    </tfoot>
                  )}
                </table>
              </div>
            </div>

            {/* Split (gasto / aportación) */}
            <div className="card">
              <button className="card-header" style={{ width: '100%', cursor: 'pointer' }} onClick={() => setSplitOpen(!splitOpen)}>
                <Icon name={splitOpen ? 'chevronDown' : 'chevronRight'} size={14} className="text-muted" />
                <span className="card-title">Repartos</span>
                <span className="text-muted text-xs" style={{ marginLeft: 8 }}>
                  Gasto: {expense.map(e => `${getMember(e.memberId).name} ${e.pct}%`).join(' · ')}
                  {' · '}
                  Aportación: {contribution.map(c => `${getMember(c.memberId).name} ${c.pct}%`).join(' · ')}
                </span>
                <div className="card-actions">
                  <div className="segmented" onClick={(e) => e.stopPropagation()}>
                    <button data-active={splitMode === 'pct'} onClick={() => setSplitMode('pct')}>%</button>
                    <button data-active={splitMode === 'eur'} onClick={() => setSplitMode('eur')}>€</button>
                  </div>
                </div>
              </button>
              {splitOpen && (
                <div className="card-body" style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 16 }}>
                  <SplitBlock
                    title="Gasto"
                    subtitle="Quién consume / asume"
                    icon="shoppingCart"
                    color="var(--accent)"
                    rows={expense}
                    setRows={setExpense}
                    total={ticket.total}
                    mode={splitMode}
                    sumPct={expSum}
                  />
                  <SplitBlock
                    title="Aportación"
                    subtitle="Quién paga / aporta"
                    icon="trendingUp"
                    color="var(--ok)"
                    rows={contribution}
                    setRows={setContribution}
                    total={ticket.total}
                    mode={splitMode}
                    sumPct={contSum}
                  />
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
    </>
  );
};

const HeaderField = ({ label, value, editing, icon, mono, numeric, strong, avatar }) => (
  <div>
    <div className="label" style={{ display: 'flex', alignItems: 'center', gap: 5 }}>
      {icon && <Icon name={icon} size={11} />} {label}
    </div>
    {editing ? (
      <input className="input" defaultValue={value} />
    ) : (
      <div style={{
        fontSize: strong ? 16 : 13,
        fontFamily: mono ? 'var(--font-mono)' : (strong ? 'var(--font-display)' : 'inherit'),
        fontWeight: strong ? 600 : 500,
        textAlign: numeric ? 'right' : 'left',
        display: 'flex',
        alignItems: 'center',
        gap: 6,
        fontVariantNumeric: numeric ? 'tabular-nums' : 'normal',
      }}>
        {avatar && <Avatar member={avatar} size="sm" />}
        {value}
      </div>
    )}
  </div>
);

const SplitBlock = ({ title, subtitle, icon, color, rows, setRows, total, mode, sumPct }) => {
  const valid = Math.abs(sumPct - 100) < 0.01;
  const adultMembers = MEMBERS.filter(m => m.type === 'adulto' || m.type === 'niño');
  const addMember = (memberId) => {
    if (rows.find(r => r.memberId === memberId)) return;
    setRows([...rows, { memberId, pct: 0, amount: 0 }]);
  };
  const removeRow = (memberId) => setRows(rows.filter(r => r.memberId !== memberId));
  const updateRow = (memberId, key, val) => {
    setRows(rows.map(r => {
      if (r.memberId !== memberId) return r;
      const updated = { ...r, [key]: val };
      if (key === 'pct') updated.amount = (val / 100) * total;
      if (key === 'amount') updated.pct = (val / total) * 100;
      return updated;
    }));
  };

  const availableToAdd = adultMembers.filter(m => !rows.find(r => r.memberId === m.id));

  return (
    <div style={{ background: 'var(--bg-sunken)', borderRadius: 'var(--r-md)', padding: 14 }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 8, marginBottom: 4 }}>
        <Icon name={icon} size={15} style={{ color }} />
        <span className="font-semibold" style={{ fontSize: 14 }}>{title}</span>
      </div>
      <div className="text-xs text-muted" style={{ marginBottom: 12 }}>{subtitle}</div>

      <div style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
        {rows.map(r => {
          const m = getMember(r.memberId);
          return (
            <div key={r.memberId} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0' }}>
              <Avatar member={m} size="sm" />
              <span className="font-medium" style={{ flex: 1, fontSize: 13 }}>{m.name}</span>
              {mode === 'pct' ? (
                <>
                  <input
                    className="input"
                    style={{ width: 70, height: 30, textAlign: 'right' }}
                    value={r.pct.toFixed(0)}
                    onChange={(e) => updateRow(r.memberId, 'pct', parseFloat(e.target.value) || 0)}
                  />
                  <span className="text-muted text-xs" style={{ width: 14 }}>%</span>
                  <span className="tabular text-xs text-muted" style={{ width: 60, textAlign: 'right' }}>{fmtEur(r.amount)}</span>
                </>
              ) : (
                <>
                  <input
                    className="input"
                    style={{ width: 90, height: 30, textAlign: 'right' }}
                    value={r.amount.toFixed(2)}
                    onChange={(e) => updateRow(r.memberId, 'amount', parseFloat(e.target.value) || 0)}
                  />
                  <span className="text-muted text-xs" style={{ width: 14 }}>€</span>
                  <span className="tabular text-xs text-muted" style={{ width: 60, textAlign: 'right' }}>{r.pct.toFixed(0)}%</span>
                </>
              )}
              {rows.length > 1 && (
                <button className="btn btn-ghost btn-icon btn-sm" onClick={() => removeRow(r.memberId)}><Icon name="x" size={12} /></button>
              )}
            </div>
          );
        })}
      </div>

      {availableToAdd.length > 0 && (
        <div style={{ marginTop: 10, paddingTop: 10, borderTop: '1px dashed var(--line-strong)' }}>
          <div className="text-xs text-muted" style={{ marginBottom: 6 }}>Añadir miembro</div>
          <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap' }}>
            {availableToAdd.map(m => (
              <button key={m.id} className="chip" style={{ cursor: 'pointer' }} onClick={() => addMember(m.id)}>
                <Avatar member={m} size="sm" /> + {m.name}
              </button>
            ))}
          </div>
        </div>
      )}

      <div style={{
        marginTop: 12, paddingTop: 10, borderTop: '1px solid var(--line)',
        display: 'flex', justifyContent: 'space-between', alignItems: 'center',
      }}>
        <span className={`font-semibold text-sm ${valid ? '' : ''}`} style={{ color: valid ? 'var(--ok)' : 'var(--danger)' }}>
          Total {sumPct.toFixed(0)}%
        </span>
        <span className="tabular font-semibold">{fmtEur(rows.reduce((a, r) => a + r.amount, 0))}</span>
      </div>
      {!valid && <div className="text-xs" style={{ color: 'var(--danger)', marginTop: 4 }}>El reparto no cuadra (debe sumar 100%)</div>}
    </div>
  );
};

// === Ticket Receipt SVG ===
const TicketReceipt = ({ ticket, prov, loc, lines }) => {
  const date = fmtDate(ticket.date);
  return (
    <div className="ticket-image" style={{ paddingTop: 22, paddingBottom: 22 }}>
      <div style={{ textAlign: 'center', fontWeight: 700, fontSize: 13, letterSpacing: '0.05em', marginBottom: 4 }}>
        {prov?.name?.toUpperCase() || 'GASTO MANUAL'}
      </div>
      {loc && (
        <div style={{ textAlign: 'center', fontSize: 10, marginBottom: 2 }}>
          {loc.name}
        </div>
      )}
      {loc && (
        <div style={{ textAlign: 'center', fontSize: 9.5, color: '#5e564b', marginBottom: 8 }}>
          {loc.address}
        </div>
      )}
      <div style={{ borderTop: '1px dashed #b8a890', borderBottom: '1px dashed #b8a890', padding: '6px 0', display: 'flex', justifyContent: 'space-between', fontSize: 10 }}>
        <span>{date}</span>
        <span>{ticket.time}</span>
      </div>
      {ticket.ticketNum && (
        <div style={{ fontSize: 9.5, color: '#5e564b', padding: '4px 0' }}>
          Ticket: {ticket.ticketNum} {ticket.cashier && `· ${ticket.cashier}`}
        </div>
      )}

      <div style={{ marginTop: 8, marginBottom: 8 }}>
        {(lines.length ? lines : [
          { text: 'PRODUCTO 1', qty: 1, total: ticket.total * 0.4 },
          { text: 'PRODUCTO 2', qty: 2, total: ticket.total * 0.35 },
          { text: 'PRODUCTO 3', qty: 1, total: ticket.total * 0.25 },
        ]).slice(0, 12).map((l, i) => (
          <div key={i} style={{ display: 'flex', justifyContent: 'space-between', fontSize: 10, padding: '1px 0' }}>
            <span style={{ flex: 1, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', paddingRight: 8 }}>
              {l.qty > 1 && <span style={{ color: '#5e564b' }}>{l.qty}× </span>}
              {l.text}
            </span>
            <span style={{ fontVariantNumeric: 'tabular-nums' }}>{l.total.toFixed(2)}</span>
          </div>
        ))}
        {lines.length > 12 && <div style={{ fontSize: 9, color: '#5e564b', textAlign: 'center', marginTop: 4 }}>... +{lines.length - 12} líneas</div>}
      </div>

      <div style={{ borderTop: '1px dashed #b8a890', paddingTop: 6, fontSize: 10 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
          <span>Base</span><span>{ticket.base.toFixed(2)}</span>
        </div>
        <div style={{ display: 'flex', justifyContent: 'space-between' }}>
          <span>IVA</span><span>{ticket.vatTotal.toFixed(2)}</span>
        </div>
        <div style={{ display: 'flex', justifyContent: 'space-between', fontWeight: 700, fontSize: 12, marginTop: 4, borderTop: '1px solid #2a2522', paddingTop: 4 }}>
          <span>TOTAL EUR</span><span>{ticket.total.toFixed(2)}</span>
        </div>
      </div>

      <div style={{ marginTop: 14, textAlign: 'center', fontSize: 9, color: '#5e564b' }}>
        ¡Gracias por su compra!
      </div>
      <div style={{ marginTop: 8, height: 28, display: 'flex', alignItems: 'center', justifyContent: 'center', gap: 1 }}>
        {[...Array(40)].map((_, i) => (
          <div key={i} style={{ width: i % 3 === 0 ? 2 : 1, height: 24, background: '#1f1b16' }}></div>
        ))}
      </div>
    </div>
  );
};

Object.assign(window, { TicketDetail });
