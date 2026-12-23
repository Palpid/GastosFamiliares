// === Configuración + Telegram + Periódicos ===
const SettingsPage = ({ subview = 'miembros', onNavigate }) => {
  const tabs = [
    { id: 'miembros', label: 'Miembros y unidad familiar' },
    { id: 'periodicos', label: 'Gastos periódicos' },
    { id: 'telegram', label: 'Telegram bot' },
    { id: 'banco', label: 'Importación bancaria' },
    { id: 'ajustes', label: 'Ajustes generales' },
  ];
  return (
    <>
      <PageHeader
        breadcrumb={[{ label: 'Configuración' }, { label: tabs.find(t => t.id === subview)?.label }]}
        title="Configuración"
        onNavigate={onNavigate}
      />
      <div className="page-content">
        <div className="tab-bar">
          {tabs.map(t => (
            <button key={t.id} className="tab" data-active={subview === t.id} onClick={() => onNavigate(`settings-${t.id}`)}>
              {t.label}
            </button>
          ))}
        </div>
        {subview === 'miembros' && <MembersSettings />}
        {subview === 'periodicos' && <RecurringSettings />}
        {subview === 'telegram' && <TelegramSettings />}
        {subview === 'banco' && <BankImportSettings />}
        {subview === 'ajustes' && <GeneralSettings />}
      </div>
    </>
  );
};

const MembersSettings = () => (
  <div>
    <div className="card" style={{ marginBottom: 16 }}>
      <div className="card-header">
        <span className="card-title">Unidad familiar — Familia García-Pérez</span>
        <button className="btn btn-ghost btn-sm" style={{ marginLeft: 'auto' }}><Icon name="edit" size={12} /> Editar</button>
      </div>
      <div className="card-body" style={{ display: 'grid', gridTemplateColumns: 'repeat(3, 1fr)', gap: 14 }}>
        <div><div className="label">Nombre</div><div>Familia García-Pérez</div></div>
        <div><div className="label">Creada</div><div>15 enero 2024</div></div>
        <div><div className="label">Plan</div><div>Personal · Gratuito</div></div>
      </div>
    </div>

    <div className="card">
      <div className="card-header">
        <span className="card-title">Miembros</span>
        <button className="btn btn-primary btn-sm" style={{ marginLeft: 'auto' }}><Icon name="plus" size={12} /> Invitar miembro</button>
      </div>
      <table className="table">
        <thead><tr><th>Miembro</th><th>Tipo</th><th>Email</th><th>Telegram</th><th>Rol</th><th></th></tr></thead>
        <tbody>
          {MEMBERS.map(m => (
            <tr key={m.id}>
              <td>
                <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                  <Avatar member={m} size="md" />
                  <span className="font-medium">{m.name}</span>
                </div>
              </td>
              <td><span className="chip" style={{ textTransform: 'capitalize' }}>{m.type}</span></td>
              <td className="text-muted text-xs">{m.email || '—'}</td>
              <td className="text-muted text-xs">{m.telegram ? `@${m.telegram}` : '—'}</td>
              <td>{m.role}</td>
              <td><button className="btn btn-ghost btn-icon btn-sm"><Icon name="edit" size={12} /></button></td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  </div>
);

const RecurringSettings = () => {
  const items = [
    { name: 'Hipoteca', amount: 850, freq: 'Mensual · día 1', cat: 'Vivienda', next: '01/06/2026', member: 'David', active: true },
    { name: 'Luz (Iberdrola)', amount: 78, freq: 'Mensual · día 15', cat: 'Suministros', next: '15/05/2026', member: 'Loli', active: true },
    { name: 'Internet (Movistar)', amount: 45, freq: 'Mensual · día 8', cat: 'Suministros', next: '08/06/2026', member: 'David', active: true },
    { name: 'Netflix', amount: 13.99, freq: 'Mensual · día 20', cat: 'Ocio', next: '20/05/2026', member: 'Loli', active: true },
    { name: 'Seguro coche', amount: 425, freq: 'Anual · enero', cat: 'Transporte', next: '15/01/2027', member: 'David', active: true },
    { name: 'Gimnasio', amount: 35, freq: 'Mensual · día 5', cat: 'Salud', next: '05/06/2026', member: 'David', active: false },
  ];
  return (
    <div className="table-wrap">
      <div style={{ padding: 12, borderBottom: '1px solid var(--line)' }}>
        <button className="btn btn-primary"><Icon name="plus" size={14} /> Nuevo gasto periódico</button>
      </div>
      <table className="table">
        <thead><tr><th>Concepto</th><th className="td-numeric">Importe</th><th>Frecuencia</th><th>Categoría</th><th>Próxima fecha</th><th>Aporta</th><th>Estado</th><th></th></tr></thead>
        <tbody>
          {items.map(i => (
            <tr key={i.name} className="selectable">
              <td className="cell-strong">{i.name}</td>
              <td className="td-numeric tabular cell-strong">{fmtEur(i.amount)}</td>
              <td className="text-muted">{i.freq}</td>
              <td><span className="chip">{i.cat}</span></td>
              <td className="td-mono cell-muted">{i.next}</td>
              <td>{i.member}</td>
              <td>
                <span className={`status-pill ${i.active ? 'status-validated' : 'status-voided'}`}>
                  <span className="status-dot"></span>{i.active ? 'Activo' : 'Pausado'}
                </span>
              </td>
              <td><Icon name="chevronRight" size={14} className="text-muted" /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

const TelegramSettings = () => (
  <div style={{ display: 'grid', gridTemplateColumns: '1fr 380px', gap: 20 }}>
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div className="card">
        <div className="card-header">
          <Icon name="telegram" size={14} style={{ color: '#0088cc' }} />
          <span className="card-title">Estado del bot</span>
          <span className="status-pill status-validated" style={{ marginLeft: 'auto' }}><span className="status-dot"></span>Conectado</span>
        </div>
        <div className="card-body">
          <div style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 14 }}>
            <div>
              <div className="label">Bot</div>
              <div className="font-medium">@gastosfamiliares_bot</div>
            </div>
            <div>
              <div className="label">Última actividad</div>
              <div>Hace 2 horas</div>
            </div>
            <div>
              <div className="label">Tickets recibidos (mes)</div>
              <div className="font-medium">23</div>
            </div>
            <div>
              <div className="label">Tasa de éxito OCR</div>
              <div className="font-medium">94%</div>
            </div>
          </div>
        </div>
      </div>

      <div className="card">
        <div className="card-header"><span className="card-title">Cómo enviar un ticket</span></div>
        <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: 12, fontSize: 13.5 }}>
          {[
            ['1', 'Habla con el bot', 'Abre Telegram y busca @gastosfamiliares_bot'],
            ['2', 'Envía la foto del ticket', 'Saca foto bien iluminada del ticket completo'],
            ['3', 'Confirma con el bot', 'El bot detecta proveedor, importe y líneas; tú confirmas'],
            ['4', 'Validación en el backoffice', 'El admin revisa y valida desde esta web'],
          ].map(([n, t, d]) => (
            <div key={n} style={{ display: 'flex', gap: 12 }}>
              <div style={{ width: 28, height: 28, borderRadius: '50%', background: 'var(--accent-soft)', color: 'var(--accent)', display: 'flex', alignItems: 'center', justifyContent: 'center', fontWeight: 700, fontFamily: 'var(--font-display)', flexShrink: 0 }}>{n}</div>
              <div>
                <div className="font-semibold">{t}</div>
                <div className="text-muted text-xs">{d}</div>
              </div>
            </div>
          ))}
        </div>
      </div>

      <div className="card">
        <div className="card-header"><span className="card-title">Miembros con Telegram vinculado</span></div>
        <div style={{ padding: 14, display: 'flex', flexDirection: 'column', gap: 10 }}>
          {MEMBERS.filter(m => m.telegram).map(m => (
            <div key={m.id} style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
              <Avatar member={m} size="md" />
              <div style={{ flex: 1 }}>
                <div className="font-medium">{m.name}</div>
                <div className="text-muted text-xs">@{m.telegram}</div>
              </div>
              <span className="status-pill status-validated"><span className="status-dot"></span>Activo</span>
            </div>
          ))}
        </div>
      </div>
    </div>

    <div style={{ position: 'sticky', top: 80, alignSelf: 'start' }}>
      <PhoneFrame />
    </div>
  </div>
);

// === iPhone-frame Telegram conversation ===
const PhoneFrame = () => {
  return (
    <div style={{
      width: 340, height: 690, borderRadius: 50, background: '#1a1a1c',
      padding: 12, boxShadow: '0 30px 60px -20px rgba(0,0,0,0.4), 0 0 0 1px rgba(0,0,0,0.1)',
      margin: '0 auto', position: 'relative',
    }}>
      <div style={{
        width: '100%', height: '100%', borderRadius: 40, overflow: 'hidden',
        background: '#efefef', position: 'relative', display: 'flex', flexDirection: 'column',
      }}>
        {/* Notch */}
        <div style={{
          position: 'absolute', top: 8, left: '50%', transform: 'translateX(-50%)',
          width: 110, height: 30, background: '#1a1a1c', borderRadius: 18, zIndex: 10,
        }}></div>

        {/* Status bar */}
        <div style={{
          padding: '14px 24px 6px', display: 'flex', justifyContent: 'space-between',
          fontSize: 13, fontWeight: 600, color: '#000',
        }}>
          <span>9:41</span>
          <span style={{ display: 'flex', gap: 4, alignItems: 'center' }}>
            <Icon name="signal" size={12} /> <Icon name="wifi" size={12} /> 87%
          </span>
        </div>

        {/* Telegram header */}
        <div style={{
          background: '#517da2', color: '#fff', padding: '10px 14px',
          display: 'flex', alignItems: 'center', gap: 10,
        }}>
          <span style={{ fontSize: 20 }}>‹</span>
          <div style={{
            width: 32, height: 32, borderRadius: '50%', background: '#fff', color: '#517da2',
            display: 'flex', alignItems: 'center', justifyContent: 'center', fontWeight: 700, fontSize: 13,
          }}>GF</div>
          <div style={{ flex: 1 }}>
            <div style={{ fontSize: 14, fontWeight: 600 }}>Gastos Familiares Bot</div>
            <div style={{ fontSize: 11, opacity: 0.85 }}>bot · activo ahora</div>
          </div>
          <Icon name="moreVertical" size={16} />
        </div>

        {/* Messages */}
        <div style={{
          flex: 1, padding: '12px 12px 80px', overflow: 'auto', background: '#cbd6e0',
          backgroundImage: 'radial-gradient(circle at 20% 30%, rgba(255,255,255,0.4) 0%, transparent 50%), radial-gradient(circle at 70% 70%, rgba(255,255,255,0.3) 0%, transparent 50%)',
          display: 'flex', flexDirection: 'column', gap: 8,
        }}>
          <BotMsg time="14:32">¡Hola David! 👋 Envíame la foto de un ticket cuando quieras.</BotMsg>
          <UserPhotoMsg time="14:33" />
          <UserMsg time="14:33">Compra de hoy</UserMsg>
          <BotMsg time="14:33">Procesando imagen... 🔍</BotMsg>
          <BotMsg time="14:34">
            <div style={{ fontWeight: 600, marginBottom: 6 }}>📋 Ticket detectado</div>
            <div style={{ fontSize: 12.5, lineHeight: 1.5 }}>
              <b>Mercadona</b> · Av. Cortes Valencianas<br/>
              <b>04/05/2026</b> 18:24<br/>
              <b>Total:</b> 47,82 €<br/>
              <b>Líneas:</b> 11 productos<br/>
            </div>
          </BotMsg>
          <BotMsg time="14:34">¿Confirmar el ticket? ✅</BotMsg>
          <UserMsg time="14:34">Sí, confirmar</UserMsg>
          <BotMsg time="14:34">¡Listo! ✓ Ticket guardado y pendiente de validación en el backoffice.</BotMsg>
        </div>

        {/* Input */}
        <div style={{
          position: 'absolute', bottom: 0, left: 0, right: 0,
          background: '#f5f5f5', padding: '8px 10px 18px', display: 'flex', gap: 8, alignItems: 'center',
          borderTop: '1px solid #d0d0d0',
        }}>
          <div style={{ width: 22, height: 22, color: '#888' }}>+</div>
          <div style={{ flex: 1, background: '#fff', borderRadius: 16, padding: '8px 12px', fontSize: 12, color: '#999' }}>Mensaje</div>
          <div style={{ width: 22, height: 22, color: '#517da2' }}><Icon name="mic" size={20} /></div>
        </div>

        {/* Home indicator */}
        <div style={{
          position: 'absolute', bottom: 6, left: '50%', transform: 'translateX(-50%)',
          width: 130, height: 4, background: '#1a1a1c', borderRadius: 4,
        }}></div>
      </div>
    </div>
  );
};

const BotMsg = ({ children, time }) => (
  <div style={{ alignSelf: 'flex-start', maxWidth: '82%' }}>
    <div style={{
      background: '#fff', padding: '8px 10px', borderRadius: '12px 12px 12px 2px',
      fontSize: 12.5, lineHeight: 1.45, boxShadow: '0 1px 1px rgba(0,0,0,0.06)',
    }}>
      {children}
      <div style={{ fontSize: 9, color: '#888', textAlign: 'right', marginTop: 2 }}>{time}</div>
    </div>
  </div>
);

const UserMsg = ({ children, time }) => (
  <div style={{ alignSelf: 'flex-end', maxWidth: '82%' }}>
    <div style={{
      background: '#dcf2ff', padding: '8px 10px', borderRadius: '12px 12px 2px 12px',
      fontSize: 12.5, lineHeight: 1.45, boxShadow: '0 1px 1px rgba(0,0,0,0.06)',
    }}>
      {children}
      <div style={{ fontSize: 9, color: '#5a8aa0', textAlign: 'right', marginTop: 2 }}>{time} ✓✓</div>
    </div>
  </div>
);

const UserPhotoMsg = ({ time }) => (
  <div style={{ alignSelf: 'flex-end', maxWidth: '78%' }}>
    <div style={{
      background: '#dcf2ff', padding: 4, borderRadius: '12px 12px 2px 12px',
      boxShadow: '0 1px 1px rgba(0,0,0,0.06)',
    }}>
      <div style={{
        width: 200, height: 240, borderRadius: 8, overflow: 'hidden',
        background: '#f5ecd9',
        backgroundImage: 'repeating-linear-gradient(0deg, transparent 0 6px, rgba(0,0,0,0.04) 6px 7px), radial-gradient(circle at 50% 30%, rgba(0,0,0,0.04), transparent 70%)',
        display: 'flex', alignItems: 'center', justifyContent: 'center', flexDirection: 'column',
        fontSize: 8, padding: 16, color: '#3a2f24', fontFamily: "'Courier New', monospace",
      }}>
        <div style={{ fontWeight: 700, fontSize: 9, marginBottom: 4 }}>MERCADONA</div>
        <div style={{ marginBottom: 4 }}>Av. Cortes Valencianas</div>
        <div style={{ width: '100%', borderTop: '1px dashed #8a7558', margin: '4px 0' }}></div>
        {['LECHE SEMI 1L  1.05', 'PAN BAGUETTE   0.45', 'TOMATE PERA    2.30', 'POLLO BANDEJA  5.45', 'YOGUR NAT x4   1.39', 'ACEITE OLIVA   7.80', 'PLATANO KG     1.89', 'COCA-COLA 2L   2.15', 'JAMON COCIDO   3.20', 'GALLETAS MARIA 1.85', 'PAPEL HIG x12  6.99'].map((l, i) => (
          <div key={i} style={{ width: '100%', display: 'flex', justifyContent: 'space-between' }}>
            <span>{l.slice(0, 14)}</span><span>{l.slice(14)}</span>
          </div>
        ))}
        <div style={{ width: '100%', borderTop: '1px dashed #8a7558', margin: '4px 0' }}></div>
        <div style={{ width: '100%', display: 'flex', justifyContent: 'space-between', fontWeight: 700 }}>
          <span>TOTAL</span><span>47.82</span>
        </div>
      </div>
      <div style={{ fontSize: 9, color: '#5a8aa0', textAlign: 'right', marginTop: 2, paddingRight: 4 }}>{time} ✓✓</div>
    </div>
  </div>
);

const GeneralSettings = () => (
  <div className="card" style={{ maxWidth: 720 }}>
    <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
      <div>
        <div className="font-semibold" style={{ marginBottom: 4 }}>Moneda</div>
        <div className="text-xs text-muted" style={{ marginBottom: 8 }}>Moneda principal de la unidad familiar.</div>
        <select className="select" style={{ maxWidth: 200 }}><option>EUR — Euro (€)</option></select>
      </div>
      <div>
        <div className="font-semibold" style={{ marginBottom: 4 }}>Idioma</div>
        <select className="select" style={{ maxWidth: 200 }}><option>Español</option><option>English</option><option>Català</option></select>
      </div>
      <div>
        <div className="font-semibold" style={{ marginBottom: 4 }}>Periodo de cierre</div>
        <div className="text-xs text-muted" style={{ marginBottom: 8 }}>Día del mes en que se cierra el periodo contable.</div>
        <select className="select" style={{ maxWidth: 200 }}><option>Día 1 (mes natural)</option><option>Día 25</option></select>
      </div>
      <div>
        <div className="font-semibold" style={{ marginBottom: 4 }}>Auto-validación</div>
        <div className="text-xs text-muted" style={{ marginBottom: 8 }}>Validar automáticamente tickets con &gt;95% de confianza OCR.</div>
        <label style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
          <input type="checkbox" defaultChecked /> Activado
        </label>
      </div>
      <div style={{ paddingTop: 16, borderTop: '1px solid var(--line)' }}>
        <button className="btn btn-primary">Guardar cambios</button>
      </div>
    </div>
  </div>
);

Object.assign(window, { SettingsPage });
