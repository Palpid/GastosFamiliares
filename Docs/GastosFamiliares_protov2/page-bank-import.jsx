// === Configuración de importación de extracto bancario ===

// Extracto de ejemplo (como vendría de un CSV de banco español, con cabeceras de metadatos)
const SAMPLE_STATEMENT = {
  filename: 'extracto_BBVA_mayo2026.csv',
  columns: ['A', 'B', 'C', 'D', 'E', 'F', 'G'],
  // Todas las líneas del fichero, en bruto. Las primeras son metadatos del banco.
  lines: [
    ['BBVA — Banco Bilbao Vizcaya Argentaria', '', '', '', '', '', ''],
    ['Cuenta:', 'ES91 0182 ···· ···· ···· 3201', '', '', '', '', ''],
    ['Periodo:', '01/05/2026', 'a', '31/05/2026', '', '', ''],
    ['', '', '', '', '', '', ''],
    ['Nº', 'Fecha Oper.', 'Fecha Valor', 'Concepto', 'Importe', 'Divisa', 'Saldo'],
    ['1', '02/05/2026', '02/05/2026', 'COMPRA TARJ. MERCADONA TERRASSA', '-64,56', 'EUR', '2.418,90'],
    ['2', '02/05/2026', '03/05/2026', 'BIZUM DE LOLI GARCIA', '+42,00', 'EUR', '2.460,90'],
    ['3', '01/05/2026', '01/05/2026', 'RECIBO IBERDROLA CLIENTES SAU', '-78,50', 'EUR', '2.376,90'],
    ['4', '30/04/2026', '30/04/2026', 'NOMINA EMPRESA ACME SL', '+2.400,00', 'EUR', '2.455,40'],
    ['5', '29/04/2026', '29/04/2026', 'COMPRA TARJ. REPSOL E.S.', '-55,40', 'EUR', '55,40'],
    ['6', '28/04/2026', '28/04/2026', 'TRANSF. ALQUILER PISO', '-850,00', 'EUR', '110,80'],
  ],
  headerLineDefault: 5, // línea (1-based) donde están los encabezados
};

// Definición de los campos mapeables
const MAPPING_FIELDS = [
  { id: 'lineNumber', label: 'Número de línea', icon: 'fileText', required: false, hint: 'Identificador de orden del movimiento' },
  { id: 'date', label: 'Fecha del movimiento', icon: 'calendar', required: true, hint: 'Fecha de operación o valor' },
  { id: 'description', label: 'Concepto', icon: 'tag', required: true, hint: 'Texto descriptivo del movimiento' },
  { id: 'balance', label: 'Saldo total', icon: 'trendingUp', required: false, hint: 'Saldo de la cuenta tras el movimiento' },
];

// Formatos de extracto guardados (uno por entidad)
const SAVED_FORMATS = [
  { id: 'f1', bank: 'BBVA', color: '#1464a5', fileType: 'CSV', amountMode: 'single', accounts: 2, lastImport: '02/05/2026', movements: 148, complete: true },
  { id: 'f2', bank: 'CaixaBank', color: '#007eae', fileType: 'XLS', amountMode: 'split', accounts: 1, lastImport: '28/04/2026', movements: 63, complete: true },
  { id: 'f3', bank: 'ING', color: '#ff6200', fileType: 'CSV', amountMode: 'single', accounts: 3, lastImport: '30/04/2026', movements: 211, complete: true },
];

// === Lista de formatos + editor ===
const BankImportSettings = () => {
  const [view, setView] = React.useState(null); // null = lista; 'new' o id = editor

  if (view) {
    const fmt = view === 'new' ? null : SAVED_FORMATS.find(f => f.id === view);
    return <BankFormatEditor format={fmt} onBack={() => setView(null)} />;
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      <div className="card">
        <div className="card-header">
          <Icon name="fileText" size={14} className="text-muted" />
          <span className="card-title">Formatos de importación bancaria</span>
          <span className="badge badge-info" style={{ marginLeft: 8 }}><span className="badge-dot"></span>Fase 2</span>
          <div className="card-actions">
            <button className="btn btn-primary btn-sm" onClick={() => setView('new')}>
              <Icon name="plus" size={13} /> Nuevo formato
            </button>
          </div>
        </div>
        <div className="card-body">
          <p className="text-muted" style={{ margin: 0, fontSize: 13, maxWidth: 720, lineHeight: 1.55 }}>
            Cada entidad bancaria exporta sus extractos en un formato distinto. Define un formato por banco
            (estructura de columnas, línea de cabeceras y ubicación del IBAN) y se reutilizará en todas las
            cuentas de esa entidad. El IBAN se extrae de cada fichero, así que un mismo formato cubre varias cuentas.
          </p>
        </div>
      </div>

      <div className="format-grid">
        {SAVED_FORMATS.map(f => (
          <button key={f.id} className="format-card" onClick={() => setView(f.id)}>
            <div className="format-card-top">
              <div className="format-logo" style={{ background: f.color }}>{f.bank[0]}</div>
              <div style={{ flex: 1, minWidth: 0 }}>
                <div className="format-name">{f.bank}</div>
                <div className="text-muted text-xs">{f.fileType} · importe {f.amountMode === 'single' ? 'columna única' : 'entrada/salida'}</div>
              </div>
              <span className="badge badge-ok"><span className="badge-dot"></span>Activo</span>
            </div>
            <div className="format-stats">
              <div className="format-stat">
                <div className="format-stat-value">{f.accounts}</div>
                <div className="format-stat-label">{f.accounts === 1 ? 'cuenta' : 'cuentas'}</div>
              </div>
              <div className="format-stat">
                <div className="format-stat-value">{f.movements}</div>
                <div className="format-stat-label">movimientos</div>
              </div>
              <div className="format-stat">
                <div className="format-stat-value" style={{ fontSize: 13 }}>{f.lastImport}</div>
                <div className="format-stat-label">última import.</div>
              </div>
            </div>
            <div className="format-card-foot">
              <Icon name="edit" size={12} /> Editar mapeo
              <Icon name="chevronRight" size={14} style={{ marginLeft: 'auto' }} />
            </div>
          </button>
        ))}

        <button className="format-card format-card-new" onClick={() => setView('new')}>
          <div className="format-new-inner">
            <div className="format-new-icon"><Icon name="plus" size={22} /></div>
            <div className="font-semibold">Añadir formato</div>
            <div className="text-muted text-xs" style={{ marginTop: 2 }}>Configura una nueva entidad</div>
          </div>
        </button>
      </div>
    </div>
  );
};

// === Editor de un formato concreto ===
const BankFormatEditor = ({ format, onBack }) => {
  const editing = !!format;
  const [loaded, setLoaded] = React.useState(editing);
  const [amountMode, setAmountMode] = React.useState(format?.amountMode || 'single'); // 'single' | 'split'
  const [aiRunning, setAiRunning] = React.useState(false);
  const [aiDone, setAiDone] = React.useState(false);
  const [account, setAccount] = React.useState({ bank: format?.bank || '' });
  const [ibanSource, setIbanSource] = React.useState(editing ? { line: 2, col: 'B' } : { line: 0, col: '' });
  const [mapping, setMapping] = React.useState(editing
    ? { lineNumber: 'A', date: 'B', description: 'D', balance: 'G', amountSingle: format?.amountMode === 'single' ? 'E' : '', amountIn: format?.amountMode === 'split' ? 'E' : '', amountOut: format?.amountMode === 'split' ? 'F' : '' }
    : { lineNumber: '', date: '', description: '', balance: '', amountSingle: '', amountIn: '', amountOut: '' });
  const [hasHeader, setHasHeader] = React.useState(false);
  const [headerLine, setHeaderLine] = React.useState(editing ? SAMPLE_STATEMENT.headerLineDefault : 0); // 0 = sin cabecera; n = nº de línea (1-based)
  const [aiConfidence, setAiConfidence] = React.useState({});

  // Los encabezados se leen de la línea indicada (si la hay)
  const headerCells = headerLine > 0 ? (SAMPLE_STATEMENT.lines[headerLine - 1] || []) : [];
  const colOptions = SAMPLE_STATEMENT.columns.map((c, i) => ({
    value: c,
    label: headerCells[i] ? `${c} — ${headerCells[i]}` : `Columna ${c}`,
  }));

  const setMap = (k, v) => setMapping(m => ({ ...m, [k]: v }));

  // Valor del IBAN extraído dinámicamente de la celda indicada
  const ibanValue = (ibanSource.line > 0 && ibanSource.col)
    ? ((SAMPLE_STATEMENT.lines[ibanSource.line - 1] || [])[SAMPLE_STATEMENT.columns.indexOf(ibanSource.col)] || '')
    : '';

  const loadSample = () => {
    setLoaded(true);
    setAiDone(false);
    setHeaderLine(0);
    setIbanSource({ line: 0, col: '' });
    setMapping({ lineNumber: '', date: '', description: '', balance: '', amountSingle: '', amountIn: '', amountOut: '' });
  };

  const runAI = () => {
    setAiRunning(true);
    setAiDone(false);
    setTimeout(() => {
      // La IA detecta una columna única de importe con signo
      setAmountMode('single');
      setHeaderLine(SAMPLE_STATEMENT.headerLineDefault);
      setAccount({ bank: 'BBVA' });
      setIbanSource({ line: 2, col: 'B' });
      setMapping({
        lineNumber: 'A',
        date: 'B',
        description: 'D',
        balance: 'G',
        amountSingle: 'E',
        amountIn: '',
        amountOut: '',
      });
      setAiConfidence({
        lineNumber: 0.99, date: 0.95, description: 0.92, balance: 0.97, amountSingle: 0.94,
        bank: 0.88, headerLine: 0.96,
      });
      setAiRunning(false);
      setAiDone(true);
    }, 1900);
  };

  const ConfBadge = ({ field }) => {
    const c = aiConfidence[field];
    if (!c) return null;
    const lvl = c > 0.9 ? 'high' : c > 0.75 ? 'mid' : 'low';
    return (
      <span className="ai-conf" title={`Sugerido por IA · ${Math.round(c*100)}% confianza`}>
        <Icon name="sparkles" size={10} />
        {Math.round(c * 100)}%
      </span>
    );
  };

  const ColSelect = ({ field, value }) => (
    <div className="map-select-wrap">
      <select className="select" value={value} onChange={(e) => setMap(field, e.target.value)} data-mapped={!!value}>
        <option value="">— Sin asignar —</option>
        {colOptions.map(o => <option key={o.value} value={o.value}>{o.label}</option>)}
      </select>
      <ConfBadge field={field} />
    </div>
  );

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
      {/* Cabecera del editor */}
      <div className="editor-bar">
        <button className="btn btn-ghost btn-sm" onClick={onBack}>
          <Icon name="chevronLeft" size={14} /> Formatos
        </button>
        <Icon name="chevronRight" size={13} className="text-muted" />
        <span className="font-semibold">{editing ? format.bank : 'Nuevo formato'}</span>
        {editing && <span className="text-muted text-xs">· {format.accounts} {format.accounts === 1 ? 'cuenta' : 'cuentas'} usando este formato</span>}
      </div>

      {/* Intro + carga */}
      <div className="card">
        <div className="card-header">
          <Icon name="fileText" size={14} className="text-muted" />
          <span className="card-title">{editing ? `Extracto de ${format.bank}` : 'Importación de extracto bancario'}</span>
          <span className="badge badge-info" style={{ marginLeft: 8 }}><span className="badge-dot"></span>Fase 2</span>
        </div>
        <div className="card-body">
          <p className="text-muted" style={{ margin: '0 0 16px', fontSize: 13, maxWidth: 680, lineHeight: 1.55 }}>
            Define cómo leer los extractos de tu banco para conciliarlos con los tickets registrados.
            Carga un extracto de ejemplo y asigna cada columna manualmente, o deja que la IA detecte
            la estructura automáticamente.
          </p>

          {!loaded ? (
            <div className="dropzone" onClick={loadSample}>
              <Icon name="download" size={26} className="text-muted" />
              <div className="font-semibold" style={{ marginTop: 10 }}>Cargar extracto de ejemplo</div>
              <div className="text-muted text-xs" style={{ marginTop: 4 }}>Arrastra un archivo CSV / XLS o haz clic para usar uno de muestra</div>
            </div>
          ) : (
            <div className="loaded-file">
              <div className="file-chip">
                <div className="file-icon"><Icon name="fileText" size={16} /></div>
                <div style={{ flex: 1 }}>
                  <div className="font-medium text-sm">{SAMPLE_STATEMENT.filename}</div>
                  <div className="text-muted text-xs">{SAMPLE_STATEMENT.lines.length} líneas · {SAMPLE_STATEMENT.columns.length} columnas detectadas</div>
                </div>
                <button className="btn btn-ghost btn-sm" onClick={() => { setLoaded(false); setAiDone(false); }}>
                  <Icon name="x" size={13} /> Quitar
                </button>
              </div>
            </div>
          )}
        </div>
      </div>

      {loaded && (
        <>
          {/* Vista previa del extracto */}
          <div className="card">
            <div className="card-header">
              <span className="card-title">Vista previa del extracto</span>
              <div style={{ marginLeft: 'auto', display: 'flex', alignItems: 'center', gap: 8 }}>
                <span className="text-xs text-muted">Línea de encabezados</span>
                <div className="map-select-wrap" style={{ width: 'auto' }}>
                  <input
                    className="input"
                    type="number"
                    min="0"
                    max={SAMPLE_STATEMENT.lines.length}
                    value={headerLine}
                    onChange={(e) => setHeaderLine(Math.max(0, parseInt(e.target.value) || 0))}
                    style={{ width: 64, textAlign: 'center' }}
                    data-mapped={headerLine > 0}
                  />
                  <ConfBadge field="headerLine" />
                </div>
                <span className="text-xs text-muted" style={{ maxWidth: 180 }}>
                  {headerLine > 0 ? `Las líneas 1–${headerLine - 1 || 0} se ignoran como cabecera` : '0 = el fichero no tiene encabezados'}
                </span>
              </div>
            </div>
            <div style={{ overflowX: 'auto' }}>
              <table className="table preview-table">
                <thead>
                  <tr>
                    <th style={{ width: 36 }}><div className="col-letter">#</div></th>
                    {SAMPLE_STATEMENT.columns.map((c, i) => {
                      const mappedTo = Object.entries(mapping).find(([, v]) => v === c);
                      return (
                        <th key={c}>
                          <div className="col-letter">{c}</div>
                          {mappedTo && <div className="col-mapped">{mapLabel(mappedTo[0])}</div>}
                        </th>
                      );
                    })}
                  </tr>
                </thead>
                <tbody>
                  {SAMPLE_STATEMENT.lines.map((row, ri) => {
                    const lineNo = ri + 1;
                    const isHeader = headerLine === lineNo;
                    const isMeta = headerLine > 0 && lineNo < headerLine;
                    const rowClass = isHeader ? 'header-row' : isMeta ? 'meta-row' : '';
                    return (
                      <tr key={ri} className={rowClass}>
                        <td className="line-num">{lineNo}</td>
                        {row.map((cell, ci) => {
                          const col = SAMPLE_STATEMENT.columns[ci];
                          const isMapped = !isMeta && !isHeader && Object.values(mapping).includes(col);
                          const isAmount = !isMeta && !isHeader && (cell.startsWith('+') || cell.startsWith('-'));
                          return (
                            <td key={ci} className={`${isMapped ? 'cell-highlight' : ''} ${isHeader ? 'cell-strong' : ''}`} style={isAmount ? { fontVariantNumeric: 'tabular-nums', color: cell.startsWith('+') ? 'var(--ok)' : 'var(--ink-1)', textAlign: 'right', fontWeight: 500 } : {}}>
                              {cell}
                            </td>
                          );
                        })}
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          </div>

          {/* Asignación */}
          <div className="card">
            <div className="card-header">
              <span className="card-title">Asignación de columnas</span>
              <div className="card-actions">
                <button className="btn btn-primary btn-sm" onClick={runAI} disabled={aiRunning}>
                  <Icon name={aiRunning ? 'refresh' : 'sparkles'} size={13} className={aiRunning ? 'spin' : ''} />
                  {aiRunning ? 'Analizando extracto…' : 'Detectar con IA'}
                </button>
              </div>
            </div>

            {aiDone && (
              <div className="ai-banner">
                <Icon name="sparkles" size={15} style={{ color: 'var(--accent)' }} />
                <span style={{ flex: 1 }}>
                  La IA ha analizado el extracto y propuesto una asignación. Revisa las sugerencias antes de guardar.
                </span>
                <button className="btn btn-ghost btn-sm" onClick={() => { setMapping({ lineNumber: '', date: '', description: '', balance: '', amountSingle: '', amountIn: '', amountOut: '' }); setAiDone(false); setAiConfidence({}); }}>
                  Descartar
                </button>
              </div>
            )}

            <div className="card-body" style={{ display: 'flex', flexDirection: 'column', gap: 22 }}>
              {/* Formato / entidad */}
              <div className="map-section">
                <div className="map-section-title">Formato de importación</div>
                <div className="map-grid">
                  <div className="map-row">
                    <div className="map-label"><Icon name="box" size={13} /> Banco / Entidad<span className="req">*</span></div>
                    <div className="map-select-wrap">
                      <input className="input" placeholder="Ej: ING" value={account.bank} onChange={(e) => setAccount(a => ({ ...a, bank: e.target.value }))} data-mapped={!!account.bank} />
                      <ConfBadge field="bank" />
                    </div>
                    <div className="map-hint">Nombre del formato. Un único formato sirve para todas tus cuentas de esta entidad.</div>
                  </div>
                  <div className="map-row">
                    <div className="map-label"><Icon name="fileText" size={13} /> Ubicación del IBAN en el extracto</div>
                    <div className="iban-locator">
                      <div className="locator-field">
                        <span className="locator-tag">Línea</span>
                        <input
                          className="input"
                          type="number"
                          min="0"
                          max={SAMPLE_STATEMENT.lines.length}
                          value={ibanSource.line}
                          onChange={(e) => setIbanSource(s => ({ ...s, line: Math.max(0, parseInt(e.target.value) || 0) }))}
                          style={{ width: 56, textAlign: 'center' }}
                          data-mapped={ibanSource.line > 0}
                        />
                      </div>
                      <div className="locator-field">
                        <span className="locator-tag">Columna</span>
                        <select className="select" value={ibanSource.col} onChange={(e) => setIbanSource(s => ({ ...s, col: e.target.value }))} style={{ width: 70 }} data-mapped={!!ibanSource.col}>
                          <option value="">—</option>
                          {SAMPLE_STATEMENT.columns.map(c => <option key={c} value={c}>{c}</option>)}
                        </select>
                      </div>
                      <ConfBadge field="iban" />
                    </div>
                    <div className="map-hint">
                      {ibanValue
                        ? <>Se extraerá de cada extracto. En el ejemplo: <span className="iban-preview">{ibanValue}</span></>
                        : 'El IBAN es dinámico: indica dónde aparece y se leerá de cada fichero importado.'}
                    </div>
                  </div>
                </div>
              </div>

              {/* Columnas estructurales */}
              <div className="map-section">
                <div className="map-section-title">Columnas del movimiento</div>
                <div className="map-grid">
                  {MAPPING_FIELDS.map(f => (
                    <div className="map-row" key={f.id}>
                      <div className="map-label">
                        <Icon name={f.icon} size={13} /> {f.label}
                        {f.required && <span className="req">*</span>}
                      </div>
                      <ColSelect field={f.id} value={mapping[f.id]} />
                      <div className="map-hint">{f.hint}</div>
                    </div>
                  ))}
                </div>
              </div>

              {/* Importe — modo único o entrada/salida */}
              <div className="map-section">
                <div className="map-section-title" style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                  Importe del movimiento
                  <div className="segmented" style={{ marginLeft: 'auto' }}>
                    <button data-active={amountMode === 'single'} onClick={() => setAmountMode('single')}>Columna única (con signo)</button>
                    <button data-active={amountMode === 'split'} onClick={() => setAmountMode('split')}>Entrada / Salida separadas</button>
                  </div>
                </div>

                {amountMode === 'single' ? (
                  <div className="map-grid">
                    <div className="map-row">
                      <div className="map-label"><Icon name="trendingUp" size={13} /> Importe (entrada y salida)<span className="req">*</span></div>
                      <ColSelect field="amountSingle" value={mapping.amountSingle} />
                      <div className="map-hint">Una sola columna donde los positivos son ingresos y los negativos gastos</div>
                    </div>
                  </div>
                ) : (
                  <div className="map-grid map-grid-2">
                    <div className="map-row">
                      <div className="map-label"><Icon name="arrowDown" size={13} style={{ color: 'var(--ok)' }} /> Entrada / Ingreso<span className="req">*</span></div>
                      <ColSelect field="amountIn" value={mapping.amountIn} />
                      <div className="map-hint">Columna de abonos / ingresos</div>
                    </div>
                    <div className="map-row">
                      <div className="map-label"><Icon name="arrowUp" size={13} style={{ color: 'var(--danger)' }} /> Salida / Gasto<span className="req">*</span></div>
                      <ColSelect field="amountOut" value={mapping.amountOut} />
                      <div className="map-hint">Columna de cargos / gastos</div>
                    </div>
                  </div>
                )}
              </div>
            </div>

            <div className="card-footer-bar">
              <div className="text-muted text-xs" style={{ flex: 1 }}>
                <Icon name="info" size={12} /> La configuración se aplicará a futuras importaciones de este banco.
              </div>
              <button className="btn btn-secondary">Probar importación</button>
              <button className="btn btn-primary"><Icon name="check" size={14} /> Guardar configuración</button>
            </div>
          </div>
        </>
      )}
    </div>
  );
};

function mapLabel(key) {
  return ({
    lineNumber: 'Nº línea',
    date: 'Fecha',
    description: 'Concepto',
    balance: 'Saldo',
    amountSingle: 'Importe',
    amountIn: 'Entrada',
    amountOut: 'Salida',
  })[key] || key;
}

Object.assign(window, { BankImportSettings });
