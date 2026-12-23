// === Catálogos: 4 sub-pages ===
const CatalogPage = ({ subview = 'articulos', onNavigate }) => {
  const tabs = [
    { id: 'articulos', label: 'Artículos específicos' },
    { id: 'genericos', label: 'Genéricos' },
    { id: 'categorias', label: 'Categorías' },
    { id: 'proveedores', label: 'Proveedores y locales' },
  ];
  return (
    <>
      <PageHeader
        breadcrumb={[{ label: 'Catálogos' }, { label: tabs.find(t => t.id === subview)?.label }]}
        title="Catálogos"
        actions={<button className="btn btn-primary"><Icon name="plus" size={14} /> Nuevo</button>}
        onNavigate={onNavigate}
      />
      <div className="page-content">
        <div className="tab-bar">
          {tabs.map(t => (
            <button key={t.id} className="tab" data-active={subview === t.id} onClick={() => onNavigate(`catalog-${t.id}`)}>
              {t.label}
            </button>
          ))}
        </div>
        {subview === 'articulos' && <ArticulosTable />}
        {subview === 'genericos' && <GenericosTable />}
        {subview === 'categorias' && <CategoriasTree />}
        {subview === 'proveedores' && <ProveedoresTable />}
      </div>
    </>
  );
};

const ArticulosTable = () => {
  const items = [
    { id: 'a1', name: 'Coca-Cola Zero 2L', generic: 'Refresco cola', brand: 'Coca-Cola', cat: 'Bebidas', uses: 9, lastPrice: 2.15 },
    { id: 'a2', name: 'Aceite Hacendado V.E. 1L', generic: 'Aceite oliva V.E.', brand: 'Hacendado', cat: 'Despensa', uses: 3, lastPrice: 7.80 },
    { id: 'a3', name: 'Pechuga pollo bandeja', generic: 'Pollo', brand: '—', cat: 'Carnes', uses: 5, lastPrice: 5.45 },
    { id: 'a4', name: 'Yogur natural Hacendado pack 4', generic: 'Yogur natural', brand: 'Hacendado', cat: 'Lácteos', uses: 8, lastPrice: 1.39 },
    { id: 'a5', name: 'Pan baguette Mercadona', generic: 'Pan', brand: 'Mercadona', cat: 'Panadería', uses: 14, lastPrice: 0.45 },
    { id: 'a6', name: 'Detergente Colón duo-cápsulas', generic: 'Detergente', brand: 'Colón', cat: 'Limpieza', uses: 1, lastPrice: 9.75 },
    { id: 'a7', name: 'Café Marcilla mezcla 250g', generic: 'Café molido', brand: 'Marcilla', cat: 'Despensa', uses: 4, lastPrice: 2.40 },
    { id: 'a8', name: 'Plátano Canarias kg', generic: 'Plátano', brand: '—', cat: 'Frutas', uses: 12, lastPrice: 1.89 },
  ];
  return (
    <div className="table-wrap">
      <div style={{ padding: 12, display: 'flex', gap: 8, borderBottom: '1px solid var(--line)' }}>
        <input className="input input-search" placeholder="Buscar artículo..." style={{ flex: 1, maxWidth: 320 }} />
        <select className="select" style={{ width: 180 }}><option>Todas las categorías</option></select>
      </div>
      <table className="table">
        <thead>
          <tr>
            <th>Artículo específico</th>
            <th>Genérico</th>
            <th>Marca</th>
            <th>Categoría</th>
            <th className="td-numeric">Apariciones</th>
            <th className="td-numeric">Último precio</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {items.map(i => (
            <tr key={i.id} className="selectable">
              <td className="cell-strong">{i.name}</td>
              <td><span className="chip">{i.generic}</span></td>
              <td className="cell-muted">{i.brand}</td>
              <td>{i.cat}</td>
              <td className="td-numeric tabular">{i.uses}</td>
              <td className="td-numeric tabular cell-strong">{fmtEur(i.lastPrice)}</td>
              <td><Icon name="chevronRight" size={14} className="text-muted" /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

const GenericosTable = () => {
  const items = [
    { name: 'Pan', cat: 'Panadería', items: 4, alias: 'pan, baguette, hogaza' },
    { name: 'Yogur natural', cat: 'Lácteos', items: 3, alias: 'yogur, yogures' },
    { name: 'Aceite oliva V.E.', cat: 'Despensa', items: 6, alias: 'aceite oliva, AOVE' },
    { name: 'Refresco cola', cat: 'Bebidas', items: 5, alias: 'coca, cola, refresco' },
    { name: 'Pollo', cat: 'Carnes', items: 9, alias: 'pollo, pechuga, muslos' },
    { name: 'Plátano', cat: 'Frutas', items: 2, alias: 'plátano, banana' },
    { name: 'Café molido', cat: 'Despensa', items: 4, alias: 'café, molido' },
  ];
  return (
    <div className="table-wrap">
      <table className="table">
        <thead>
          <tr><th>Genérico</th><th>Categoría asignada</th><th className="td-numeric">Artículos</th><th>Alias</th><th></th></tr>
        </thead>
        <tbody>
          {items.map(i => (
            <tr key={i.name} className="selectable">
              <td className="cell-strong">{i.name}</td>
              <td>{i.cat}</td>
              <td className="td-numeric tabular">{i.items}</td>
              <td className="cell-muted text-xs">{i.alias}</td>
              <td><Icon name="chevronRight" size={14} className="text-muted" /></td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
};

const CategoriasTree = () => {
  const tree = [
    { id: 'c1', name: 'Alimentación', children: [
      { id: 'c2', name: 'Supermercado', count: 14 },
      { id: 'c3', name: 'Frutería', count: 5 },
      { id: 'c4', name: 'Carnicería', count: 3 },
    ]},
    { id: 'c5', name: 'Hogar', children: [
      { id: 'c6', name: 'Limpieza', count: 4 },
      { id: 'c7', name: 'Mantenimiento', count: 2 },
    ]},
    { id: 'c8', name: 'Transporte', children: [
      { id: 'c9', name: 'Combustible', count: 7 },
      { id: 'c10', name: 'Parking', count: 3 },
    ]},
    { id: 'c11', name: 'Ocio y restaurantes', children: [
      { id: 'c12', name: 'Restaurantes', count: 6 },
      { id: 'c13', name: 'Cafetería', count: 9 },
    ]},
  ];
  return (
    <div className="card">
      <div className="card-body" style={{ display: 'grid', gridTemplateColumns: 'repeat(2, 1fr)', gap: 16 }}>
        {tree.map(parent => {
          const cat = getCategory(parent.id);
          return (
            <div key={parent.id}>
              <div style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '8px 0', borderBottom: '1px solid var(--line)', marginBottom: 6 }}>
                <span style={{ width: 10, height: 10, borderRadius: 3, background: cat?.color || '#999' }}></span>
                <span className="font-semibold">{parent.name}</span>
                <button className="btn btn-ghost btn-sm" style={{ marginLeft: 'auto' }}><Icon name="plus" size={11} /> Subcategoría</button>
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 2, paddingLeft: 18 }}>
                {parent.children.map(c => (
                  <div key={c.id} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 8px', fontSize: 13, borderRadius: 'var(--r-sm)' }} className="hover-row">
                    <span style={{ width: 6, height: 6, borderRadius: 50, background: cat?.color || '#999', opacity: 0.6 }}></span>
                    <span style={{ flex: 1 }}>{c.name}</span>
                    <span className="text-muted text-xs">{c.count} usos</span>
                    <button className="btn btn-ghost btn-icon btn-sm"><Icon name="edit" size={11} /></button>
                  </div>
                ))}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};

const ProveedoresTable = () => {
  return (
    <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))', gap: 12 }}>
      {PROVIDERS.map(p => {
        const locales = LOCALES.filter(l => l.providerId === p.id);
        const tickets = TICKETS.filter(t => t.providerId === p.id).length;
        return (
          <div key={p.id} className="card">
            <div className="card-body">
              <div style={{ display: 'flex', alignItems: 'center', gap: 10, marginBottom: 10 }}>
                <div style={{ width: 36, height: 36, borderRadius: 8, background: 'var(--bg-sunken)', display: 'flex', alignItems: 'center', justifyContent: 'center', fontFamily: 'var(--font-display)', fontWeight: 700 }}>
                  {p.name[0]}
                </div>
                <div style={{ flex: 1 }}>
                  <div className="font-semibold">{p.name}</div>
                  <div className="text-xs text-muted">{p.cif} · {tickets} tickets</div>
                </div>
              </div>
              <div className="text-xs" style={{ color: 'var(--ink-3)', marginBottom: 6 }}>Locales registrados</div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
                {locales.map(l => (
                  <div key={l.id} style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12 }}>
                    <Icon name="mapPin" size={11} className="text-muted" />
                    <span style={{ flex: 1 }}>{l.name}</span>
                    <span className="text-muted text-xs">{l.address.split(',')[0]}</span>
                  </div>
                ))}
                <button className="btn btn-ghost btn-sm" style={{ marginTop: 4, alignSelf: 'flex-start' }}><Icon name="plus" size={11} /> Local</button>
              </div>
            </div>
          </div>
        );
      })}
    </div>
  );
};

Object.assign(window, { CatalogPage });
