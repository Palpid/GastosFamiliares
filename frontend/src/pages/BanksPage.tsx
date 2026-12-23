import { useState, useEffect, useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  banks as bankApi,
  bankAccounts as accountApi,
  members as memberApi,
} from '../api/client';
import type {
  BankResponse,
  CreateBankRequest,
  UpdateBankRequest,
  BankAccountResponse,
  CreateBankAccountRequest,
  UpdateBankAccountRequest,
  BankAccountBalanceResponse,
  MemberResponse,
} from '../api/types';
import { Drawer } from '../components/Drawer';
import PageHeader from '../components/PageHeader';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import toast from 'react-hot-toast';

function formatCurrency(value: number): string {
  return new Intl.NumberFormat('es-ES', { style: 'currency', currency: 'EUR' }).format(value);
}

// ── Tab definitions ──────────────────────────────────────────────────────────
const TABS = [
  { id: 'bancos', label: 'Bancos' },
  { id: 'cuentas', label: 'Cuentas' },
] as const;

type TabId = (typeof TABS)[number]['id'];

// ── Main component ───────────────────────────────────────────────────────────
export function BanksPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && TABS.some(t => t.id === tabParam) ? tabParam : 'bancos'
  );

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
    { label: 'Bancos' },
    { label: TABS.find(t => t.id === activeTab)?.label ?? '' },
  ];

  return (
    <div className="page">
      <PageHeader title="Bancos" breadcrumb={breadcrumb} />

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

      {activeTab === 'bancos' && <BancosTab />}
      {activeTab === 'cuentas' && <CuentasTab />}
    </div>
  );
}

// ── Bancos Tab ───────────────────────────────────────────────────────────────
function BancosTab() {
  const [data, setData] = useState<BankResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState('');
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);
  const [selected, setSelected] = useState<BankResponse | null>(null);

  // Form state
  const [name, setName] = useState('');
  const [swiftCode, setSwiftCode] = useState('');
  const [isActive, setIsActive] = useState(true);
  const [formatFile, setFormatFile] = useState<File | null>(null);
  const [learningFormat, setLearningFormat] = useState(false);

  const fetchData = useCallback(async () => {
    try {
      const result = await bankApi.getAll();
      setData(result);
    } catch {
      toast.error('Error al cargar bancos');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  const filtered = useMemo(() => {
    if (!search.trim()) return data;
    const q = search.toLowerCase();
    return data.filter(
      b => b.name.toLowerCase().includes(q) || (b.swiftCode ?? '').toLowerCase().includes(q)
    );
  }, [data, search]);

  const openNew = () => {
    setIsNew(true);
    setSelected(null);
    setName('');
    setSwiftCode('');
    setIsActive(true);
    setDrawerOpen(true);
  };

  const openEdit = (row: BankResponse) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setSwiftCode(row.swiftCode ?? '');
    setIsActive(row.isActive);
    setDrawerOpen(true);
  };

  const handleSave = async () => {
    try {
      if (isNew) {
        const req: CreateBankRequest = { name, swiftCode: swiftCode || null, isActive };
        await bankApi.create(req);
        toast.success('Banco creado');
      } else if (selected) {
        const req: UpdateBankRequest = { name, swiftCode: swiftCode || null, fileHelpersConfig: selected.fileHelpersConfig, isActive };
        await bankApi.update(selected.id, req);
        toast.success('Banco actualizado');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar este banco?')) return;
    try {
      await bankApi.delete(selected.id);
      toast.success('Banco eliminado');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  const handleLearnFormat = async () => {
    if (!selected || !formatFile) {
      toast.error('Selecciona un archivo CSV de ejemplo');
      return;
    }
    setLearningFormat(true);
    try {
      const updated = await bankApi.learnFormat(selected.id, formatFile);
      toast.success('Formato aprendido correctamente');
      setSelected(updated);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al aprender formato');
    } finally {
      setLearningFormat(false);
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <input
          className="input input-search toolbar-search"
          type="text"
          placeholder="Buscar bancos..."
          value={search}
          onChange={e => setSearch(e.target.value)}
        />
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNew}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo banco
        </button>
      </div>

      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Nombre</th>
              <th>SWIFT</th>
              <th style={{ width: 80 }}>Estado</th>
              <th style={{ width: 40 }}></th>
            </tr>
          </thead>
          <tbody>
            {filtered.length === 0 ? (
              <tr>
                <td colSpan={4}>
                  <EmptyState icon="bank" title="Sin resultados" action={{ label: 'Nuevo banco', onClick: openNew }} />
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
                    <td className="cell-muted">{row.swiftCode || '—'}</td>
                    <td>
                      <span className={`chip ${row.isActive ? 'chip-success' : 'chip-muted'}`}>
                        {row.isActive ? 'Activo' : 'Inactivo'}
                      </span>
                    </td>
                    <td><Icon name="chevronRight" size={14} style={{ color: 'var(--ink-3)' }} /></td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      <Drawer open={drawerOpen} onClose={() => setDrawerOpen(false)} title={isNew ? 'Nuevo banco' : 'Editar banco'}>
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={e => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>SWIFT</label>
          <input className="input" type="text" value={swiftCode} onChange={e => setSwiftCode(e.target.value)} placeholder="Código SWIFT / BIC" />
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={isActive} onChange={e => setIsActive(e.target.checked)} />
            Activo
          </label>
        </div>

        {/* Format learning section — only in edit mode */}
        {!isNew && selected && (
          <div style={{ borderTop: '1px solid var(--line)', paddingTop: 12, marginTop: 8 }}>
            <label style={{ display: 'flex', flexDirection: 'column', gap: 4, fontSize: 13, fontWeight: 500 }}>
              Aprender formato de extracto
            </label>
            <p style={{ fontSize: 12, color: 'var(--ink-3)', margin: '4px 0 8px' }}>
              Sube un CSV de ejemplo del banco. La IA analizará su estructura (delimitador, columnas, formato de fechas) y lo guardará para futuras importaciones.
            </p>
            {selected.fileHelpersConfig ? (
              <span className="chip chip-success" style={{ marginBottom: 8 }}>
                ✓ Formato configurado
              </span>
            ) : (
              <span className="chip" style={{ marginBottom: 8, background: '#fff3e0', color: '#e65100' }}>
                ⚠ Sin formato — las importaciones no funcionarán
              </span>
            )}
            <input
              type="file"
              accept=".csv,.txt"
              onChange={e => setFormatFile(e.target.files?.[0] ?? null)}
              style={{ fontSize: 13, marginBottom: 8 }}
            />
            <button
              className="btn btn-secondary btn-sm"
              onClick={handleLearnFormat}
              disabled={learningFormat || !formatFile}
              style={{ width: '100%' }}
            >
              {learningFormat ? 'Analizando...' : 'Analizar y guardar formato'}
            </button>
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

// ── Cuentas Tab ──────────────────────────────────────────────────────────────
function CuentasTab() {
  const [accounts, setAccounts] = useState<BankAccountResponse[]>([]);
  const [bankData, setBankData] = useState<BankResponse[]>([]);
  const [memberData, setMemberData] = useState<MemberResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [search, setSearch] = useState('');
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);
  const [selected, setSelected] = useState<BankAccountResponse | null>(null);

  // Form state
  const [bankId, setBankId] = useState(0);
  const [accountNumber, setAccountNumber] = useState('');
  const [alias, setAlias] = useState('');
  const [currency, setCurrency] = useState('EUR');
  const [accIsActive, setAccIsActive] = useState(true);
  const [selectedMemberIds, setSelectedMemberIds] = useState<number[]>([]);
  const [initialBalance, setInitialBalance] = useState('');
  const [initialBalanceDate, setInitialBalanceDate] = useState('');
  const [currentBalance, setCurrentBalance] = useState<BankAccountBalanceResponse | null>(null);

  const fetchData = useCallback(async () => {
    try {
      const [accs, banks, mems] = await Promise.all([
        accountApi.getAll(),
        bankApi.getAll(),
        memberApi.getAll(),
      ]);
      setAccounts(accs);
      setBankData(banks);
      setMemberData(mems);
    } catch {
      toast.error('Error al cargar cuentas');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  const bankMap = useMemo(() => {
    const m = new Map<number, string>();
    bankData.forEach(b => m.set(b.id, b.name));
    return m;
  }, [bankData]);


  const filtered = useMemo(() => {
    if (!search.trim()) return accounts;
    const q = search.toLowerCase();
    return accounts.filter(
      a => (a.accountNumber ?? '').toLowerCase().includes(q)
        || (a.alias ?? '').toLowerCase().includes(q)
        || (bankMap.get(a.bankId) ?? '').toLowerCase().includes(q)
    );
  }, [accounts, search, bankMap]);

  const openNew = () => {
    setIsNew(true);
    setSelected(null);
    setBankId(bankData[0]?.id ?? 0);
    setAccountNumber('');
    setAlias('');
    setCurrency('EUR');
    setAccIsActive(true);
    setSelectedMemberIds([]);
    setInitialBalance('0');
    setInitialBalanceDate('');
    setCurrentBalance(null);
    setDrawerOpen(true);
  };

  const openEdit = (row: BankAccountResponse) => {
    setIsNew(false);
    setSelected(row);
    setBankId(row.bankId);
    setAccountNumber(row.accountNumber ?? '');
    setAlias(row.alias ?? '');
    setCurrency(row.currency ?? 'EUR');
    setAccIsActive(row.isActive);
    setSelectedMemberIds(row.memberIds);
    setInitialBalance(String(row.initialBalance));
    setInitialBalanceDate(row.initialBalanceDate ?? '');
    setCurrentBalance(null);
    setDrawerOpen(true);
    accountApi.getBalance(row.id).then(setCurrentBalance).catch(() => {});
  };

  const handleSave = async () => {
    try {
      if (isNew) {
        const req: CreateBankAccountRequest = {
          bankId,
          accountNumber: accountNumber || null,
          alias: alias || null,
          currency: currency || null,
          isActive: accIsActive,
          initialBalance: parseFloat(initialBalance) || 0,
          initialBalanceDate: initialBalanceDate || null,
          memberIds: selectedMemberIds,
        };
        await accountApi.create(req);
        toast.success('Cuenta creada');
      } else if (selected) {
        const req: UpdateBankAccountRequest = {
          accountNumber: accountNumber || null,
          alias: alias || null,
          currency: currency || null,
          isActive: accIsActive,
          initialBalance: parseFloat(initialBalance) || 0,
          initialBalanceDate: initialBalanceDate || null,
        };
        await accountApi.update(selected.id, req);
        // Update members separately
        await accountApi.updateMembers(selected.id, { memberIds: selectedMemberIds });
        toast.success('Cuenta actualizada');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar esta cuenta?')) return;
    try {
      await accountApi.delete(selected.id);
      toast.success('Cuenta eliminada');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  const toggleMember = (memberId: number) => {
    setSelectedMemberIds(prev =>
      prev.includes(memberId)
        ? prev.filter(id => id !== memberId)
        : [...prev, memberId]
    );
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <input
          className="input input-search toolbar-search"
          type="text"
          placeholder="Buscar cuentas..."
          value={search}
          onChange={e => setSearch(e.target.value)}
        />
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNew}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nueva cuenta
        </button>
      </div>

      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Banco</th>
              <th>Número</th>
              <th>Alias</th>
              <th>Moneda</th>
              <th style={{ textAlign: 'right' }}>Saldo inicial</th>
              <th>Miembros</th>
              <th style={{ width: 80 }}>Estado</th>
              <th style={{ width: 40 }}></th>
            </tr>
          </thead>
          <tbody>
            {filtered.length === 0 ? (
              <tr>
                <td colSpan={8}>
                  <EmptyState icon="bank" title="Sin resultados" action={{ label: 'Nueva cuenta', onClick: openNew }} />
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
                    <td className="cell-strong">{bankMap.get(row.bankId) ?? `Banco #${row.bankId}`}</td>
                    <td className="cell-muted">{row.accountNumber || '—'}</td>
                    <td>{row.alias || '—'}</td>
                    <td className="cell-muted">{row.currency || '—'}</td>
                    <td className="cell-muted" style={{ textAlign: 'right', fontFamily: 'var(--font-mono)' }}>{formatCurrency(row.initialBalance)}</td>
                    <td>
                      {row.memberIds.length === 0
                        ? <span className="cell-muted">—</span>
                        : <span className="chip">{row.memberIds.length}</span>
                      }
                    </td>
                    <td>
                      <span className={`chip ${row.isActive ? 'chip-success' : 'chip-muted'}`}>
                        {row.isActive ? 'Activo' : 'Inactivo'}
                      </span>
                    </td>
                    <td><Icon name="chevronRight" size={14} style={{ color: 'var(--ink-3)' }} /></td>
                  </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      <Drawer open={drawerOpen} onClose={() => setDrawerOpen(false)} title={isNew ? 'Nueva cuenta' : 'Editar cuenta'}>
        <div className="form-group">
          <label>Banco</label>
          <select className="select" value={bankId} onChange={e => setBankId(Number(e.target.value))} disabled={!isNew}>
            {bankData.map(b => (
              <option key={b.id} value={b.id}>{b.name}</option>
            ))}
          </select>
        </div>
        <div className="form-group">
          <label>Número de cuenta</label>
          <input className="input" type="text" value={accountNumber} onChange={e => setAccountNumber(e.target.value)} placeholder="IBAN o número" />
        </div>
        <div className="form-group">
          <label>Alias</label>
          <input className="input" type="text" value={alias} onChange={e => setAlias(e.target.value)} placeholder="Nombre descriptivo" />
        </div>
        <div className="form-group">
          <label>Moneda</label>
          <select className="select" value={currency} onChange={e => setCurrency(e.target.value)}>
            <option value="EUR">EUR</option>
            <option value="USD">USD</option>
            <option value="GBP">GBP</option>
          </select>
        </div>
        <div className="form-group">
          <label>Saldo inicial</label>
          <input className="input" type="number" step="0.01" value={initialBalance} onChange={e => setInitialBalance(e.target.value)} placeholder="0,00" />
        </div>
        <div className="form-group">
          <label>Fecha del saldo inicial</label>
          <input className="input" type="date" value={initialBalanceDate} onChange={e => setInitialBalanceDate(e.target.value)} />
        </div>
        {!isNew && currentBalance && (
          <div className="form-group">
            <label>Saldo actual</label>
            <div style={{ fontSize: 16, fontWeight: 600 }}>{formatCurrency(currentBalance.currentBalance)}</div>
            <div className="cell-muted" style={{ fontSize: 12 }}>
              Inicial {formatCurrency(currentBalance.initialBalance)} + movimientos {formatCurrency(currentBalance.movementsSum)}
            </div>
          </div>
        )}
        <div className="form-group">
          <label>Miembros asociados</label>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 4, maxHeight: 160, overflowY: 'auto', padding: '4px 0' }}>
            {memberData.filter(m => m.isActive).map(m => (
              <label key={m.id} className="checkbox-label" style={{ fontSize: 13 }}>
                <input
                  type="checkbox"
                  checked={selectedMemberIds.includes(m.id)}
                  onChange={() => toggleMember(m.id)}
                />
                {m.name}
              </label>
            ))}
            {memberData.filter(m => m.isActive).length === 0 && (
              <span className="cell-muted" style={{ fontSize: 13 }}>No hay miembros activos</span>
            )}
          </div>
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={accIsActive} onChange={e => setAccIsActive(e.target.checked)} />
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
