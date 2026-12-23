import { useState, useEffect, useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  genericArticles as articleApi,
  equivalences as equivApi,
  categories as categoryApi,
  providers as providerApi,
  locations as locationApi,
} from '../api/client';
import type {
  GenericArticleResponse,
  CreateGenericArticleRequest,
  UpdateGenericArticleRequest,
  EquivalenceResponse,
  CategoryResponse,
  CreateCategoryRequest,
  UpdateCategoryRequest,
  ProviderResponse,
  CreateProviderRequest,
  UpdateProviderRequest,
  LocationResponse,
  CreateLocationRequest,
  UpdateLocationRequest,
} from '../api/types';
import { Drawer } from '../components/Drawer';
import PageHeader from '../components/PageHeader';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import { getCategoryColor } from '../utils/colors';
import toast from 'react-hot-toast';

// ── Tab definitions ──────────────────────────────────────────────────────────
const TABS = [
  { id: 'genericos', label: 'Genéricos' },
  { id: 'categorias', label: 'Categorías' },
  { id: 'proveedores', label: 'Proveedores y locales' },
] as const;

type TabId = (typeof TABS)[number]['id'];

// ── Origin labels ────────────────────────────────────────────────────────────
const ORIGIN_LABELS: Record<string, string> = {
  Predefined: 'Predefinido',
  Suggested: 'Sugerido',
  Manual: 'Manual',
};

// ── Main component ───────────────────────────────────────────────────────────
export function CatalogsPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && TABS.some(t => t.id === tabParam) ? tabParam : 'genericos'
  );

  // Sync tab when URL changes (sidebar navigation within same route)
  useEffect(() => {
    if (tabParam && TABS.some(t => t.id === tabParam) && tabParam !== activeTab) {
      setActiveTab(tabParam);
    }
  }, [tabParam]);

  const handleTabChange = (tab: TabId) => {
    setActiveTab(tab);
    setSearchParams({ tab }, { replace: true });
  };

  const breadcrumb = [
    { label: 'Catálogos' },
    { label: TABS.find(t => t.id === activeTab)?.label ?? '' },
  ];

  return (
    <div className="page">
      <PageHeader title="Catálogos" breadcrumb={breadcrumb} />

      <div className="tab-bar">
        {TABS.map(tab => (
          <button
            key={tab.id}
            className="tab"
            data-active={activeTab === tab.id ? 'true' : undefined}
            onClick={() => handleTabChange(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {activeTab === 'genericos' && <GenericosTab />}
      {activeTab === 'categorias' && <CategoriasTab />}
      {activeTab === 'proveedores' && <ProveedoresTab />}
    </div>
  );
}

// ── Artículos específicos placeholder ────────────────────────────────────────
// ── Genéricos Tab ────────────────────────────────────────────────────────────
function GenericosTab() {
  const [data, setData] = useState<GenericArticleResponse[]>([]);
  const [categoryData, setCategoryData] = useState<CategoryResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState('');
  const [selected, setSelected] = useState<GenericArticleResponse | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);

  // Form state
  const [name, setName] = useState('');
  const [categoryId, setCategoryId] = useState(0);
  const [isActive, setIsActive] = useState(true);
  const [equivalences, setEquivalences] = useState<EquivalenceResponse[]>([]);
  const [newEquivText, setNewEquivText] = useState('');

  const fetchData = useCallback(async () => {
    try {
      const [articles, cats] = await Promise.all([articleApi.getAll(), categoryApi.getAll()]);
      setData(articles);
      setCategoryData(cats);
    } catch {
      toast.error('Error al cargar artículos');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  useEffect(() => {
    if (selected && !isNew) {
      equivApi.getAll(selected.id).then(setEquivalences).catch(() => {});
    } else {
      setEquivalences([]);
    }
  }, [selected, isNew]);

  const filtered = useMemo(() => {
    if (!search.trim()) return data;
    const q = search.toLowerCase();
    return data.filter(
      a => a.name.toLowerCase().includes(q) || (a.categoryName ?? '').toLowerCase().includes(q)
    );
  }, [data, search]);

  const openNew = () => {
    setIsNew(true);
    setSelected(null);
    setName('');
    setCategoryId(categoryData[0]?.id ?? 0);
    setIsActive(true);
    setEquivalences([]);
    setNewEquivText('');
    setDrawerOpen(true);
  };

  const openEdit = (row: GenericArticleResponse) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setCategoryId(row.categoryId);
    setIsActive(row.isActive);
    setNewEquivText('');
    setDrawerOpen(true);
  };

  const handleSave = async () => {
    try {
      if (isNew) {
        const req: CreateGenericArticleRequest = { name, categoryId, origin: 'Manual', isActive };
        await articleApi.create(req);
        toast.success('Artículo creado');
      } else if (selected) {
        const req: UpdateGenericArticleRequest = { name, categoryId, isActive };
        await articleApi.update(selected.id, req);
        toast.success('Artículo actualizado');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar este artículo?')) return;
    try {
      await articleApi.delete(selected.id);
      toast.success('Artículo eliminado');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  const addEquivalence = async () => {
    if (!selected || !newEquivText.trim()) return;
    try {
      await equivApi.create({ specificText: newEquivText.trim(), genericArticleId: selected.id });
      setNewEquivText('');
      const updated = await equivApi.getAll(selected.id);
      setEquivalences(updated);
      toast.success('Equivalencia añadida');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al añadir');
    }
  };

  const removeEquivalence = async (id: number) => {
    try {
      await equivApi.delete(id);
      if (selected) {
        const updated = await equivApi.getAll(selected.id);
        setEquivalences(updated);
      }
      toast.success('Equivalencia eliminada');
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <input
          className="input input-search toolbar-search"
          type="text"
          placeholder="Buscar artículos..."
          value={search}
          onChange={e => setSearch(e.target.value)}
        />
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNew}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo artículo
        </button>
      </div>

      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Nombre</th>
              <th>Categoría</th>
              <th style={{ textAlign: 'right' }}>Equivalencias</th>
              <th>Origen</th>
              <th style={{ width: 40 }}></th>
            </tr>
          </thead>
          <tbody>
            {filtered.length === 0 ? (
              <tr>
                <td colSpan={5}>
                  <EmptyState
                    icon="tag"
                    title="Sin resultados"
                    action={{ label: 'Nuevo artículo', onClick: openNew }}
                  />
                </td>
              </tr>
            ) : (
              filtered.map(row => {
                const handleSelect = () => openEdit(row);
                return (
                  <tr
                    key={row.id}
                    className="selectable"
                    role="button"
                    tabIndex={0}
                    onClick={handleSelect}
                    onKeyDown={(e) => {
                      if (e.key === 'Enter' || e.key === ' ') {
                        e.preventDefault();
                        handleSelect();
                      }
                    }}
                  >
                    <td className="cell-strong">{row.name}</td>
                    <td>
                      {row.categoryName ? (
                        <span className="chip">{row.categoryName}</span>
                      ) : '—'}
                    </td>
                    <td className="td-numeric tabular">{row.equivalenceCount}</td>
                    <td className="cell-muted text-xs">{ORIGIN_LABELS[row.origin] ?? row.origin}</td>
                    <td><Icon name="chevronRight" size={14} style={{ color: 'var(--ink-3)' }} /></td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      <Drawer open={drawerOpen} onClose={() => setDrawerOpen(false)} title={isNew ? 'Nuevo artículo' : 'Editar artículo'}>
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={e => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Categoría</label>
          <select className="select" value={categoryId} onChange={e => setCategoryId(Number(e.target.value))}>
            {categoryData.map(c => (
              <option key={c.id} value={c.id}>{c.name}</option>
            ))}
          </select>
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={isActive} onChange={e => setIsActive(e.target.checked)} />
            Activo
          </label>
        </div>

        {!isNew && selected && (
          <div className="equivalences-section">
            <h4>Equivalencias</h4>
            <div className="equiv-list">
              {equivalences.map(eq => (
                <div key={eq.id} className="equiv-tag">
                  <span>{eq.specificText}</span>
                  <button className="equiv-remove" onClick={() => removeEquivalence(eq.id)}>×</button>
                </div>
              ))}
              {equivalences.length === 0 && <div className="equiv-empty">Sin equivalencias</div>}
            </div>
            <div className="equiv-add">
              <input className="input" type="text" value={newEquivText} onChange={e => setNewEquivText(e.target.value)} placeholder="Nueva equivalencia" onKeyDown={e => e.key === 'Enter' && addEquivalence()} />
              <button className="btn btn-sm btn-secondary" onClick={addEquivalence}>Añadir</button>
            </div>
          </div>
        )}

        <div className="form-actions">
          <button className="btn btn-primary" onClick={handleSave}>Guardar</button>
          {!isNew && <button className="btn btn-danger" onClick={handleDelete}>Eliminar</button>}
          <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>Cancelar</button>
        </div>
      </Drawer>
    </>
  );
}

// ── Categorías Tab ───────────────────────────────────────────────────────────
function CategoriasTab() {
  const [data, setData] = useState<CategoryResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);
  const [selected, setSelected] = useState<CategoryResponse | null>(null);

  // Form state
  const [name, setName] = useState('');
  const [parentCategoryId, setParentCategoryId] = useState<number | null>(null);
  const [catIsActive, setCatIsActive] = useState(true);

  const fetchData = useCallback(async () => {
    try {
      const result = await categoryApi.getAll();
      setData(result);
    } catch {
      toast.error('Error al cargar categorías');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  // Build tree from flat response
  const tree = useMemo(() => {
    const parents = data.filter(c => !c.parentCategoryId);
    const childrenByParent = new Map<number, CategoryResponse[]>();
    data.forEach(c => {
      if (c.parentCategoryId) {
        const list = childrenByParent.get(c.parentCategoryId) ?? [];
        list.push(c);
        childrenByParent.set(c.parentCategoryId, list);
      }
    });
    return { parents, childrenByParent };
  }, [data]);

  const openNew = (parentId?: number | null) => {
    setIsNew(true);
    setSelected(null);
    setName('');
    setParentCategoryId(parentId ?? null);
    setCatIsActive(true);
    setDrawerOpen(true);
  };

  const openEdit = (row: CategoryResponse) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setParentCategoryId(row.parentCategoryId ?? null);
    setCatIsActive(row.isActive);
    setDrawerOpen(true);
  };

  const handleSave = async () => {
    try {
      if (isNew) {
        const req: CreateCategoryRequest = { name, parentCategoryId, isActive: catIsActive };
        await categoryApi.create(req);
        toast.success('Categoría creada');
      } else if (selected) {
        const req: UpdateCategoryRequest = { name, parentCategoryId, isActive: catIsActive };
        await categoryApi.update(selected.id, req);
        toast.success('Categoría actualizada');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar esta categoría?')) return;
    try {
      await categoryApi.delete(selected.id);
      toast.success('Categoría eliminada');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={() => openNew()}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nueva categoría
        </button>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(320px, 1fr))', gap: 16 }}>
        {tree.parents.map(parent => {
          const children = tree.childrenByParent.get(parent.id) ?? [];
          const color = getCategoryColor(parent.id);
          return (
            <div key={parent.id} className="card">
              <div className="card-header">
                <span style={{ width: 10, height: 10, borderRadius: '50%', background: color, flexShrink: 0 }} />
                <h3 className="card-title">{parent.name}</h3>
                <div className="card-actions">
                  <button className="btn btn-ghost btn-sm" onClick={() => openEdit(parent)} title="Editar">
                    <Icon name="edit" size={13} />
                  </button>
                </div>
              </div>
              <div className="card-body">
                {children.map(child => {
                  const childColor = getCategoryColor(child.id);
                  return (
                    <div key={child.id} style={{ display: 'flex', alignItems: 'center', gap: 8, padding: '6px 0', borderBottom: '1px solid var(--line-soft)' }}>
                      <span style={{ width: 7, height: 7, borderRadius: '50%', background: childColor, flexShrink: 0 }} />
                      <span style={{ flex: 1, fontSize: 13, color: 'var(--ink-1)' }}>{child.name}</span>
                      <button className="btn btn-ghost btn-sm" onClick={() => openEdit(child)} title="Editar" style={{ padding: '0 4px' }}>
                        <Icon name="edit" size={12} />
                      </button>
                    </div>
                  );
                })}
                <button className="btn btn-ghost btn-sm" style={{ marginTop: 8, fontSize: 12, color: 'var(--ink-3)' }} onClick={() => openNew(parent.id)}>
                  <Icon name="plus" size={12} style={{ marginRight: 4 }} /> Subcategoría
                </button>
              </div>
            </div>
          );
        })}
      </div>

      <Drawer open={drawerOpen} onClose={() => setDrawerOpen(false)} title={isNew ? 'Nueva categoría' : 'Editar categoría'}>
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={e => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Categoría Padre</label>
          <select className="select" value={parentCategoryId ?? ''} onChange={e => setParentCategoryId(e.target.value ? Number(e.target.value) : null)}>
            <option value="">— Ninguna —</option>
            {data.filter(c => c.id !== selected?.id && !c.parentCategoryId).map(c => (
              <option key={c.id} value={c.id}>{c.name}</option>
            ))}
          </select>
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={catIsActive} onChange={e => setCatIsActive(e.target.checked)} />
            Activo
          </label>
        </div>
        <div className="form-actions">
          <button className="btn btn-primary" onClick={handleSave}>Guardar</button>
          {!isNew && <button className="btn btn-danger" onClick={handleDelete}>Eliminar</button>}
          <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>Cancelar</button>
        </div>
      </Drawer>
    </>
  );
}

// ── Proveedores Tab ──────────────────────────────────────────────────────────
function ProveedoresTab() {
  const [providerData, setProviderData] = useState<ProviderResponse[]>([]);
  const [locationMap, setLocationMap] = useState<Map<number, LocationResponse[]>>(new Map());
  const [loading, setLoading] = useState(true);

  // Provider drawer
  const [provDrawerOpen, setProvDrawerOpen] = useState(false);
  const [provIsNew, setProvIsNew] = useState(false);
  const [selectedProvider, setSelectedProvider] = useState<ProviderResponse | null>(null);
  const [provName, setProvName] = useState('');
  const [provType, setProvType] = useState('');
  const [provAliases, setProvAliases] = useState('');
  const [provIsActive, setProvIsActive] = useState(true);

  // Location drawer
  const [locDrawerOpen, setLocDrawerOpen] = useState(false);
  const [locIsNew, setLocIsNew] = useState(false);
  const [selectedLocation, setSelectedLocation] = useState<LocationResponse | null>(null);
  const [locName, setLocName] = useState('');
  const [locAddress, setLocAddress] = useState('');
  const [locCity, setLocCity] = useState('');
  const [locPostalCode, setLocPostalCode] = useState('');
  const [locNif, setLocNif] = useState('');
  const [locPhone, setLocPhone] = useState('');
  const [locEmail, setLocEmail] = useState('');
  const [locWebsite, setLocWebsite] = useState('');
  const [locType, setLocType] = useState('');
  const [locIsActive, setLocIsActive] = useState(true);

  const fetchProviders = useCallback(async () => {
    try {
      const result = await providerApi.getAll();
      setProviderData(result);
      // Fetch locations for all providers
      const locResults = await Promise.all(result.map(p => locationApi.getAll(p.id).catch(() => [])));
      const map = new Map<number, LocationResponse[]>();
      result.forEach((p, i) => map.set(p.id, locResults[i]));
      setLocationMap(map);
    } catch {
      toast.error('Error al cargar proveedores');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchProviders(); }, [fetchProviders]);

  // Provider CRUD
  const openNewProvider = () => {
    setProvIsNew(true);
    setSelectedProvider(null);
    setProvName('');
    setProvType('');
    setProvAliases('');
    setProvIsActive(true);
    setProvDrawerOpen(true);
  };

  const openEditProvider = (row: ProviderResponse) => {
    setProvIsNew(false);
    setSelectedProvider(row);
    setProvName(row.name);
    setProvType(row.type ?? '');
    setProvAliases(row.aliases ?? '');
    setProvIsActive(row.isActive);
    setProvDrawerOpen(true);
  };

  const saveProvider = async () => {
    try {
      if (provIsNew) {
        const req: CreateProviderRequest = { name: provName, type: provType || null, aliases: provAliases || null, isActive: provIsActive };
        await providerApi.create(req);
        toast.success('Proveedor creado');
      } else if (selectedProvider) {
        const req: UpdateProviderRequest = { name: provName, type: provType || null, aliases: provAliases || null, isActive: provIsActive };
        await providerApi.update(selectedProvider.id, req);
        toast.success('Proveedor actualizado');
      }
      setProvDrawerOpen(false);
      fetchProviders();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const deleteProvider = async () => {
    if (!selectedProvider || !confirm('¿Eliminar este proveedor?')) return;
    try {
      await providerApi.delete(selectedProvider.id);
      toast.success('Proveedor eliminado');
      setProvDrawerOpen(false);
      fetchProviders();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  // Location CRUD
  const openNewLocation = (providerId: number) => {
    const prov = providerData.find(p => p.id === providerId);
    if (!prov) return;
    setSelectedProvider(prov);
    setLocIsNew(true);
    setSelectedLocation(null);
    setLocName('');
    setLocAddress('');
    setLocCity('');
    setLocPostalCode('');
    setLocNif('');
    setLocPhone('');
    setLocEmail('');
    setLocWebsite('');
    setLocType('');
    setLocIsActive(true);
    setLocDrawerOpen(true);
  };

  const openEditLocation = (loc: LocationResponse) => {
    setLocIsNew(false);
    setSelectedLocation(loc);
    setLocName(loc.name);
    setLocAddress(loc.address ?? '');
    setLocCity(loc.city ?? '');
    setLocPostalCode(loc.postalCode ?? '');
    setLocNif(loc.nif ?? '');
    setLocPhone(loc.phone ?? '');
    setLocEmail(loc.email ?? '');
    setLocWebsite(loc.website ?? '');
    setLocType(loc.type ?? '');
    setLocIsActive(loc.isActive);
    setLocDrawerOpen(true);
  };

  const saveLocation = async () => {
    if (!selectedProvider) return;
    try {
      if (locIsNew) {
        const req: CreateLocationRequest = { providerId: selectedProvider.id, name: locName, address: locAddress || null, city: locCity || null, postalCode: locPostalCode || null, nif: locNif || null, phone: locPhone || null, email: locEmail || null, website: locWebsite || null, type: locType || null, isActive: locIsActive };
        await locationApi.create(req);
        toast.success('Local creado');
      } else if (selectedLocation) {
        const req: UpdateLocationRequest = { name: locName, address: locAddress || null, city: locCity || null, postalCode: locPostalCode || null, nif: locNif || null, phone: locPhone || null, email: locEmail || null, website: locWebsite || null, type: locType || null, isActive: locIsActive };
        await locationApi.update(selectedLocation.id, req);
        toast.success('Local actualizado');
      }
      setLocDrawerOpen(false);
      fetchProviders();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const deleteLocation = async () => {
    if (!selectedLocation || !confirm('¿Eliminar este local?')) return;
    try {
      await locationApi.delete(selectedLocation.id);
      toast.success('Local eliminado');
      setLocDrawerOpen(false);
      fetchProviders();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNewProvider}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo proveedor
        </button>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(auto-fill, minmax(280px, 1fr))', gap: 16 }}>
        {providerData.map(provider => {
          const locations = locationMap.get(provider.id) ?? [];
          const initial = provider.name.charAt(0).toUpperCase();
          return (
            <div key={provider.id} className="card">
              <div className="card-header">
                <span
                  style={{
                    width: 32,
                    height: 32,
                    borderRadius: '50%',
                    background: 'var(--bg-sunken)',
                    display: 'grid',
                    placeItems: 'center',
                    fontWeight: 600,
                    fontSize: 13,
                    color: 'var(--ink-2)',
                    flexShrink: 0,
                  }}
                >
                  {initial}
                </span>
                <div style={{ flex: 1, minWidth: 0 }}>
                  <h3 className="card-title">{provider.name}</h3>
                  {provider.type && <div className="card-subtitle">{provider.type}</div>}
                </div>
                <div className="card-actions">
                  <button className="btn btn-ghost btn-sm" onClick={() => openEditProvider(provider)} title="Editar">
                    <Icon name="edit" size={13} />
                  </button>
                </div>
              </div>
              <div className="card-body">
                {locations.length > 0 && (
                  <div style={{ marginBottom: 8 }}>
                    {locations.map(loc => (
                      <div key={loc.id} style={{ display: 'flex', alignItems: 'center', gap: 6, padding: '4px 0', fontSize: 12.5 }}>
                        <Icon name="mapPin" size={12} style={{ color: 'var(--ink-3)', flexShrink: 0 }} />
                        <span style={{ flex: 1, color: 'var(--ink-1)', overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                          {loc.name}{loc.city ? ` · ${loc.city}` : ''}
                        </span>
                        <button className="btn btn-ghost btn-sm" onClick={() => openEditLocation(loc)} style={{ padding: '0 4px' }}>
                          <Icon name="edit" size={11} />
                        </button>
                      </div>
                    ))}
                  </div>
                )}
                <button className="btn btn-ghost btn-sm" style={{ fontSize: 12, color: 'var(--ink-3)' }} onClick={() => openNewLocation(provider.id)}>
                  <Icon name="plus" size={12} style={{ marginRight: 4 }} /> Local
                </button>
              </div>
            </div>
          );
        })}
      </div>

      {/* Provider Drawer */}
      <Drawer open={provDrawerOpen} onClose={() => setProvDrawerOpen(false)} title={provIsNew ? 'Nuevo proveedor' : 'Editar proveedor'}>
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={provName} onChange={e => setProvName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Tipo</label>
          <input className="input" type="text" value={provType} onChange={e => setProvType(e.target.value)} placeholder="Supermercado, Farmacia..." />
        </div>
        <div className="form-group">
          <label>Alias</label>
          <input className="input" type="text" value={provAliases} onChange={e => setProvAliases(e.target.value)} placeholder="Separados por coma" />
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={provIsActive} onChange={e => setProvIsActive(e.target.checked)} />
            Activo
          </label>
        </div>
        <div className="form-actions">
          <button className="btn btn-primary" onClick={saveProvider}>Guardar</button>
          {!provIsNew && <button className="btn btn-danger" onClick={deleteProvider}>Eliminar</button>}
          <button className="btn btn-secondary" onClick={() => setProvDrawerOpen(false)}>Cancelar</button>
        </div>
      </Drawer>

      {/* Location Drawer */}
      <Drawer open={locDrawerOpen} onClose={() => setLocDrawerOpen(false)} title={locIsNew ? 'Nuevo local' : 'Editar local'}>
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={locName} onChange={e => setLocName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Dirección</label>
          <input className="input" type="text" value={locAddress} onChange={e => setLocAddress(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Ciudad</label>
          <input className="input" type="text" value={locCity} onChange={e => setLocCity(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Código postal</label>
          <input className="input" type="text" value={locPostalCode} onChange={e => setLocPostalCode(e.target.value)} />
        </div>
        <div className="form-group">
          <label>NIF/CIF</label>
          <input className="input" type="text" value={locNif} onChange={e => setLocNif(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Teléfono</label>
          <input className="input" type="text" value={locPhone} onChange={e => setLocPhone(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Email</label>
          <input className="input" type="email" value={locEmail} onChange={e => setLocEmail(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Web</label>
          <input className="input" type="text" value={locWebsite} onChange={e => setLocWebsite(e.target.value)} placeholder="https://..." />
        </div>
        <div className="form-group">
          <label>Tipo</label>
          <input className="input" type="text" value={locType} onChange={e => setLocType(e.target.value)} />
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={locIsActive} onChange={e => setLocIsActive(e.target.checked)} />
            Activo
          </label>
        </div>
        <div className="form-actions">
          <button className="btn btn-primary" onClick={saveLocation}>Guardar</button>
          {!locIsNew && <button className="btn btn-danger" onClick={deleteLocation}>Eliminar</button>}
          <button className="btn btn-secondary" onClick={() => setLocDrawerOpen(false)}>Cancelar</button>
        </div>
      </Drawer>
    </>
  );
}
