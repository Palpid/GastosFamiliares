import { useState, useEffect, useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  members as memberApi,
  periodicExpenses as periodicExpenseApi,
  categories as categoryApi,
  settings as settingsApi,
  backups as backupsApi,
  seed as seedApi,
  serviceCatalog,
  mcpPrompts as mcpPromptsApi,
  getInstanceId,
} from '../api/client';
import type {
  MemberResponse,
  CreateMemberRequest,
  UpdateMemberRequest,
  SetPasswordRequest,
  PeriodicExpenseResponse,
  PeriodicExpenseSplitDto,
  CreatePeriodicExpenseRequest,
  UpdatePeriodicExpenseRequest,
  CategoryResponse,
  BackupInfoDto,
  BackupStatusResponse,
  SeedStatusResponse,
  ServiceCatalogEntry,
  McpPrompt,
  PromptArgumentDef,
  PromptInput,
} from '../api/types';
import { Drawer } from '../components/Drawer';
import PageHeader from '../components/PageHeader';
import Avatar from '../components/Avatar';
import Icon from '../components/Icon';
import EmptyState from '../components/EmptyState';
import { getMemberColor, getCategoryColor } from '../utils/colors';
import toast from 'react-hot-toast';

// ── Tab definitions ──────────────────────────────────────────────────────────
const TABS = [
  { id: 'miembros', label: 'Miembros y unidad familiar' },
  { id: 'periodicos', label: 'Gastos periódicos' },
  { id: 'telegram', label: 'Telegram bot' },
  { id: 'ajustes', label: 'Ajustes generales' },
  { id: 'backups', label: 'Copias de seguridad' },
  { id: 'prompts-mcp', label: 'Prompts MCP' },
  { id: 'datos', label: 'Datos de ejemplo' },
] as const;

type TabId = (typeof TABS)[number]['id'];

// ── Periodicity labels ───────────────────────────────────────────────────────
const PERIODICITY_LABELS: Record<string, string> = {
  Weekly: 'Semanal',
  Monthly: 'Mensual',
  Quarterly: 'Trimestral',
  Yearly: 'Anual',
};

// ── Role mapping ─────────────────────────────────────────────────────────────
const ROLE_LABELS: Record<string, string> = {
  Admin: 'Administrador',
  Viewer: 'Solo lectura',
};

// ── Permissions mapping ──────────────────────────────────────────────────────
const PERMISSIONS_LABELS: Record<string, string> = {
  all: 'Todo',
  view: 'Solo lectura',
};

// ── Main component ───────────────────────────────────────────────────────────
export function SettingsPage() {
  const [searchParams, setSearchParams] = useSearchParams();
  const tabParam = searchParams.get('tab') as TabId | null;
  const [activeTab, setActiveTab] = useState<TabId>(
    tabParam && TABS.some(t => t.id === tabParam) ? tabParam : 'miembros'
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
    { label: 'Configuración' },
    { label: TABS.find(t => t.id === activeTab)?.label ?? '' },
  ];

  return (
    <div className="page">
      <PageHeader title="Ajustes" breadcrumb={breadcrumb} />

      <div className="tab-bar" role="tablist">
        {TABS.map(tab => (
          <button
            key={tab.id}
            className="tab"
            role="tab"
            aria-selected={activeTab === tab.id}
            data-active={activeTab === tab.id ? 'true' : undefined}
            onClick={() => handleTabChange(tab.id)}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {activeTab === 'miembros' && <MiembrosTab />}
      {activeTab === 'periodicos' && <GastosPeriodicosTab />}
      {activeTab === 'telegram' && <TelegramBotTab />}
      {activeTab === 'ajustes' && <GeneralSettingsTab />}
      {activeTab === 'backups' && <BackupsTab />}
      {activeTab === 'prompts-mcp' && <McpPromptsTab />}
      {activeTab === 'datos' && <SeedTab />}
    </div>
  );
}

// ── Miembros y unidad familiar Tab ───────────────────────────────────────────
function MiembrosTab() {
  const [data, setData] = useState<MemberResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<MemberResponse | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);

  // Form state
  const [name, setName] = useState('');
  const [type, setType] = useState('Adult');
  const [telegramId, setTelegramId] = useState('');
  const [monthlyIncome, setMonthlyIncome] = useState('0');
  const [permissions, setPermissions] = useState('all');
  const [isActive, setIsActive] = useState(true);
  const [username, setUsername] = useState('');
  const [role, setRole] = useState('');
  const [password, setPassword] = useState('');
  const [changePassword, setChangePassword] = useState('');
  const [showChangePassword, setShowChangePassword] = useState(false);

  // specs/037-agent-mcp-server (T012): solo disponible en modo remoto (agente) — el toggle se
  // guarda como parte del mismo "Guardar" principal del miembro, junto a "Activo". specs/061
  // retiró el campo de email (solo existía para el aprovisionamiento en Keycloak, código muerto
  // desde specs/048).
  const [mcpEnabled, setMcpEnabled] = useState(false);

  const fetchData = useCallback(async () => {
    try {
      const result = await memberApi.getAll();
      setData(result);
    } catch {
      toast.error('Error al cargar miembros');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  const openNew = () => {
    setIsNew(true);
    setSelected(null);
    setName('');
    setType('Adult');
    setTelegramId('');
    setMonthlyIncome('0');
    setPermissions('all');
    setIsActive(true);
    setUsername('');
    setRole('Viewer');
    setPassword('');
    setChangePassword('');
    setShowChangePassword(false);
    setMcpEnabled(false);
    setDrawerOpen(true);
  };

  const openEdit = (row: MemberResponse) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setType(row.type);
    setTelegramId(row.telegramId?.toString() ?? '');
    setMonthlyIncome(row.monthlyIncome.toString());
    setPermissions(row.permissions);
    setIsActive(row.isActive);
    setUsername(row.username ?? '');
    setRole(row.role);
    setPassword('');
    setChangePassword('');
    setShowChangePassword(false);
    setMcpEnabled(row.mcpEnabled ?? false);
    setDrawerOpen(true);
  };

  const handleSave = async () => {
    try {
      const income = parseFloat(monthlyIncome) || 0;
      if (isNew) {
        const req: CreateMemberRequest = {
          name, type,
          telegramId: telegramId ? parseInt(telegramId) : null,
          isActive, permissions,
          monthlyIncome: income,
          username: username || null,
          password: password || null,
          mcpEnabled,
        };
        await memberApi.create(req);
        toast.success('Miembro creado');
      } else if (selected) {
        const req: UpdateMemberRequest = {
          name, type,
          telegramId: telegramId ? parseInt(telegramId) : null,
          isActive, permissions,
          monthlyIncome: income,
          username: username || null,
          mcpEnabled,
        };
        await memberApi.update(selected.id, req);

        // Set password separately if requested
        if (showChangePassword && changePassword) {
          const pwdReq: SetPasswordRequest = { password: changePassword };
          await memberApi.setPassword(selected.id, pwdReq);
        }
        toast.success('Miembro actualizado');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar este miembro?')) return;
    try {
      await memberApi.delete(selected.id);
      toast.success('Miembro eliminado');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  const familyName = data.length > 0 ? 'Familia' : '—';

  return (
    <>
      {/* Family unit info card */}
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="card-header">
          <Icon name="users" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Unidad familiar — {familyName}</h2>
        </div>
        <div className="card-body" style={{ display: 'flex', gap: 24, fontSize: 13 }}>
          <span><strong>Miembros:</strong> {data.length}</span>
          <span><strong>Activos:</strong> {data.filter(m => m.isActive).length}</span>
        </div>
      </div>

      {/* Members table */}
      <div className="card">
        <div className="card-header">
          <h2 className="card-title">Miembros</h2>
          <div className="card-actions">
            <button className="btn btn-primary btn-sm" onClick={openNew}>
              <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo miembro
            </button>
          </div>
        </div>

        {/* T03/051: the 7-column table (incl. "Telegram") scrolled horizontally inside
            `.table-wrap` even before this change (T07-fix-3's pattern), but that left
            "Telegram"/"Permisos" scrolled out of the initial view on mobile — confirmed real
            capture at 375px, the task's own confirmed-broken case. `table--stack-mobile`
            collapses each row to a stacked card below 640px instead (data-label-driven, see
            styles.css) so every column stays visible without scrolling; desktop/tablet keep the
            unchanged table layout. */}
        <div className="table-wrap">
          <table className="table table--stack-mobile">
            <thead>
              <tr>
                <th>Miembro</th>
                <th>Tipo</th>
                <th>Usuario</th>
                <th>Rol</th>
                <th>Telegram</th>
                <th>Permisos</th>
                <th style={{ width: 40 }}></th>
              </tr>
            </thead>
            <tbody>
              {data.length === 0 ? (
                <tr>
                  <td colSpan={7}>
                    <EmptyState icon="users" title="Sin miembros" action={{ label: 'Nuevo miembro', onClick: openNew }} />
                  </td>
                </tr>
              ) : (
                data.map(member => {
                  const handleSelect = () => openEdit(member);
                  return (
                    <tr
                      key={member.id}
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
                      <td data-label="Miembro">
                        <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                          <Avatar name={member.name} color={getMemberColor(member.id)} size="sm" />
                          <span className="font-medium">{member.name}</span>
                        </div>
                      </td>
                      <td data-label="Tipo">
                        <span className="chip" style={{ textTransform: 'capitalize' }}>{member.type}</span>
                      </td>
                      <td className="cell-muted text-xs" data-label="Usuario">
                        {member.username ?? '—'}
                      </td>
                      <td className="text-xs" data-label="Rol">
                        {member.role ? (
                          <span className="chip">
                            {ROLE_LABELS[member.role] ?? member.role}
                          </span>
                        ) : '—'}
                      </td>
                      <td className="cell-muted text-xs" data-label="Telegram">
                        {member.telegramId ? `@${member.name.toLowerCase()}` : '—'}
                      </td>
                      <td className="cell-muted text-xs" data-label="Permisos">{PERMISSIONS_LABELS[member.permissions] ?? member.permissions}</td>
                      <td data-label=""><Icon name="chevronRight" size={14} style={{ color: 'var(--ink-3)' }} /></td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </div>

      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={isNew ? 'Nuevo miembro' : 'Editar miembro'}
        footer={
          // Fijo fuera del área con scroll (a diferencia de antes, cuando vivía dentro de
          // drawer-body junto con la tarjeta de MCP) — bug real reportado por el usuario: en una
          // ventana baja, sin ninguna pista visual de que había más contenido debajo, la tarjeta
          // "Acceso MCP" quedaba invisible salvo haciendo zoom-out para que cupiera todo.
          <div className="form-actions">
            <button className="btn btn-primary" onClick={handleSave}>Guardar</button>
            {!isNew && <button className="btn btn-danger" onClick={handleDelete}>Eliminar</button>}
            <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>Cancelar</button>
          </div>
        }
      >
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Tipo</label>
          <select className="select" value={type} onChange={(e) => setType(e.target.value)}>
            <option value="Adult">Adulto</option>
            <option value="Child">Niño</option>
          </select>
        </div>
        <div className="form-group">
          <label>Nombre de usuario</label>
          <input className="input" type="text" value={username} onChange={(e) => setUsername(e.target.value)} placeholder="Para inicio de sesión" />
        </div>
        {isNew && (
          <div className="form-group">
            <label>Contraseña</label>
            <input className="input" type="password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="Contraseña inicial" />
          </div>
        )}
        {!isNew && (
          <div className="form-group">
            <label>Contraseña</label>
            {!showChangePassword ? (
              <button className="btn btn-secondary btn-sm" onClick={() => setShowChangePassword(true)}>
                Cambiar contraseña
              </button>
            ) : (
              <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
                <input className="input" type="password" value={changePassword} onChange={(e) => setChangePassword(e.target.value)} placeholder="Nueva contraseña" style={{ flex: 1 }} />
                <button className="btn btn-secondary btn-sm" onClick={() => { setShowChangePassword(false); setChangePassword(''); }}>
                  ✕
                </button>
              </div>
            )}
          </div>
        )}
        <div className="form-group">
          <label>Rol</label>
          <select className="select" value={role} onChange={(e) => setRole(e.target.value)}>
            <option value="Admin">Administrador</option>
            <option value="Viewer">Solo lectura</option>
          </select>
        </div>
        <div className="form-group">
          <label>Telegram ID</label>
          <input className="input" type="number" value={telegramId} onChange={(e) => setTelegramId(e.target.value)} placeholder="Opcional" />
        </div>
        <div className="form-group">
          <label>Ingresos Mensuales (€)</label>
          <input className="input" type="number" step="0.01" value={monthlyIncome} onChange={(e) => setMonthlyIncome(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Permisos</label>
          <select className="select" value={permissions} onChange={(e) => setPermissions(e.target.value)}>
            <option value="all">Todo</option>
            <option value="view">Solo lectura</option>
          </select>
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={isActive} onChange={(e) => setIsActive(e.target.checked)} />
            Activo
          </label>
        </div>
        {/* specs/037-agent-mcp-server (T012): solo miembros ya creados, solo en modo remoto —
            activar MCP para un miembro que aún no existe no tiene sentido (requiere un id). El
            toggle se guarda ahora en el mismo "Guardar" principal del drawer, junto a "Activo",
            en vez de tener su propia sección "Acceso MCP" con botón separado. */}
        {!isNew && getInstanceId() && (
          <div className="form-group">
            <label className="checkbox-label">
              <input
                type="checkbox"
                checked={mcpEnabled}
                onChange={(e) => setMcpEnabled(e.target.checked)}
              />
              MCP activado
            </label>
            {selected?.mcpLinked && (
              <span className="chip" style={{ marginLeft: 8 }}>Vinculado a Keycloak</span>
            )}
          </div>
        )}
      </Drawer>
    </>
  );
}

// ── Gastos periódicos Tab ────────────────────────────────────────────────────
function GastosPeriodicosTab() {
  const [data, setData] = useState<PeriodicExpenseResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<PeriodicExpenseResponse | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);

  // Dropdown data
  const [categories, setCategories] = useState<CategoryResponse[]>([]);
  const [members, setMembers] = useState<MemberResponse[]>([]);

  // Form state
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [amount, setAmount] = useState(0);
  const [periodicity, setPeriodicity] = useState<string>('Monthly');
  const [nextDate, setNextDate] = useState('');
  const [categoryId, setCategoryId] = useState<number>(0);
  const [peIsActive, setPeIsActive] = useState(true);
  const [expenseSplits, setExpenseSplits] = useState<PeriodicExpenseSplitDto[]>([emptySplit()]);
  const [contributionSplits, setContributionSplits] = useState<PeriodicExpenseSplitDto[]>([emptySplit()]);

  // Members map for name lookups
  const memberMap = useMemo(() => {
    const map = new Map<number, string>();
    members.forEach(m => map.set(m.id, m.name));
    return map;
  }, [members]);

  const fetchData = useCallback(async () => {
    try {
      const [result, mems] = await Promise.all([periodicExpenseApi.getAll(), memberApi.getAll()]);
      setData(result);
      setMembers(mems);
    } catch {
      toast.error('Error al cargar gastos periódicos');
    } finally {
      setLoading(false);
    }
  }, []);

  const fetchCategories = useCallback(async () => {
    try {
      const cats = await categoryApi.getAll();
      setCategories(cats);
    } catch {
      toast.error('Error al cargar categorías');
    }
  }, []);

  useEffect(() => {
    fetchData();
    fetchCategories();
  }, [fetchData, fetchCategories]);

  const openNew = () => {
    setIsNew(true);
    setName('');
    setDescription('');
    setAmount(0);
    setPeriodicity('Monthly');
    setNextDate(new Date().toISOString().split('T')[0]);
    setCategoryId(categories[0]?.id ?? 0);
    setPeIsActive(true);
    setSelected(null);
    setExpenseSplits([emptySplit()]);
    setContributionSplits([emptySplit()]);
    setDrawerOpen(true);
  };

  const openEdit = (row: PeriodicExpenseResponse) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setDescription(row.description ?? '');
    setAmount(row.amount);
    setPeriodicity(row.periodicity);
    setNextDate(row.nextDate.split('T')[0]);
    setCategoryId(row.categoryId);
    setPeIsActive(row.isActive);
    setExpenseSplits(row.expenseSplits.length > 0 ? row.expenseSplits : [emptySplit()]);
    setContributionSplits(row.contributionSplits.length > 0 ? row.contributionSplits : [emptySplit()]);
    setDrawerOpen(true);
  };

  const recalcAmounts = (
    splits: PeriodicExpenseSplitDto[],
    total: number,
  ): PeriodicExpenseSplitDto[] =>
    splits.map((s) => ({ ...s, amount: Math.round(s.percentage * total / 10000) / 100 }));

  const updateSplit = (
    type: 'expense' | 'contribution',
    index: number,
    field: keyof PeriodicExpenseSplitDto,
    value: number,
  ) => {
    const setter = type === 'expense' ? setExpenseSplits : setContributionSplits;
    const splits = type === 'expense' ? expenseSplits : contributionSplits;
    const updated = splits.map((s, i) => (i === index ? { ...s, [field]: value } : s));
    setter(recalcAmounts(updated, amount));
  };

  const addSplitRow = (type: 'expense' | 'contribution') => {
    const setter = type === 'expense' ? setExpenseSplits : setContributionSplits;
    const splits = type === 'expense' ? expenseSplits : contributionSplits;
    setter([...splits, emptySplit()]);
  };

  const removeSplitRow = (type: 'expense' | 'contribution', index: number) => {
    const setter = type === 'expense' ? setExpenseSplits : setContributionSplits;
    const splits = type === 'expense' ? expenseSplits : contributionSplits;
    if (splits.length <= 1) return;
    setter(splits.filter((_, i) => i !== index));
  };

  const handleAmountChange = (newAmount: number) => {
    setAmount(newAmount);
    setExpenseSplits(recalcAmounts(expenseSplits, newAmount));
    setContributionSplits(recalcAmounts(contributionSplits, newAmount));
  };

  const handleSave = async () => {
    const cleanedExpenseSplits = expenseSplits.filter((s) => s.memberId > 0);
    const cleanedContributionSplits = contributionSplits.filter((s) => s.memberId > 0);

    try {
      if (isNew) {
        const req: CreatePeriodicExpenseRequest = {
          name,
          description: description || null,
          amount,
          periodicity,
          nextDate,
          categoryId,
          isActive: peIsActive,
          expenseSplits: cleanedExpenseSplits,
          contributionSplits: cleanedContributionSplits,
        };
        await periodicExpenseApi.create(req);
        toast.success('Gasto periódico creado');
      } else if (selected) {
        const req: UpdatePeriodicExpenseRequest = {
          name,
          description: description || null,
          amount,
          periodicity,
          nextDate,
          categoryId,
          isActive: peIsActive,
          expenseSplits: cleanedExpenseSplits,
          contributionSplits: cleanedContributionSplits,
        };
        await periodicExpenseApi.update(selected.id, req);
        toast.success('Gasto periódico actualizado');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar');
    }
  };

  const handleDelete = async () => {
    if (!selected || !confirm('¿Eliminar este gasto periódico?')) return;
    try {
      await periodicExpenseApi.delete(selected.id);
      toast.success('Gasto periódico eliminado');
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al eliminar');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  const renderSplitEditor = (
    type: 'expense' | 'contribution',
    splits: PeriodicExpenseSplitDto[],
    label: string,
  ) => (
    <div className="form-group">
      <label>{label}</label>
      {splits.map((split, i) => (
        <div key={i} className="split-row" style={{ display: 'flex', gap: '0.5rem', marginBottom: '0.25rem', alignItems: 'center' }}>
          <select
            className="select"
            value={split.memberId}
            onChange={(e) => updateSplit(type, i, 'memberId', Number(e.target.value))}
            style={{ flex: 2 }}
          >
            <option value={0}>— Miembro —</option>
            {members.map((m) => (
              <option key={m.id} value={m.id}>
                {m.name}
              </option>
            ))}
          </select>
          <input
            className="input"
            type="number"
            placeholder="%"
            value={split.percentage}
            onChange={(e) => updateSplit(type, i, 'percentage', Number(e.target.value))}
            style={{ flex: 1 }}
            min={0}
            max={100}
          />
          <span style={{ flex: 1, fontSize: '0.85em', color: '#666' }}>
            {split.amount.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' })}
          </span>
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => removeSplitRow(type, i)}
            disabled={splits.length <= 1}
            style={{ padding: '0.2rem 0.5rem' }}
          >
            ✕
          </button>
        </div>
      ))}
      <button
        type="button"
        className="btn btn-secondary btn-sm"
        onClick={() => addSplitRow(type)}
        style={{ marginTop: '0.25rem' }}
      >
        + Añadir fila
      </button>
    </div>
  );

  return (
    <>
      <div className="toolbar">
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNew}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo gasto periódico
        </button>
      </div>

      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Concepto</th>
              <th style={{ textAlign: 'right' }}>Importe</th>
              <th>Frecuencia</th>
              <th>Categoría</th>
              <th>Próxima fecha</th>
              <th>Aporta</th>
              <th>Estado</th>
              <th style={{ width: 40 }}></th>
            </tr>
          </thead>
          <tbody>
            {data.length === 0 ? (
              <tr>
                <td colSpan={8}>
                  <EmptyState icon="calendar" title="Sin gastos periódicos" action={{ label: 'Nuevo gasto periódico', onClick: openNew }} />
                </td>
              </tr>
            ) : (
              data.map(row => {
                // Get the first expense split member name (the "aporta" member)
                const aportaMemberId = row.expenseSplits.length > 0 ? row.expenseSplits[0].memberId : null;
                const aportaName = aportaMemberId ? (memberMap.get(aportaMemberId) ?? '—') : '—';
                const catColor = getCategoryColor(row.categoryId);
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
                    <td className="td-numeric tabular cell-strong">
                      {row.amount.toLocaleString('es-ES', { style: 'currency', currency: 'EUR' })}
                    </td>
                    <td className="cell-muted text-xs">
                      {PERIODICITY_LABELS[row.periodicity] ?? row.periodicity}
                    </td>
                    <td>
                      {row.categoryName ? (
                        <span className="chip">
                          <span style={{ display: 'inline-block', width: 7, height: 7, borderRadius: '50%', background: catColor, marginRight: 6 }} />
                          {row.categoryName}
                        </span>
                      ) : '—'}
                    </td>
                    <td className="td-mono cell-muted">{row.nextDate.split('T')[0]}</td>
                    <td className="cell-muted text-xs">{aportaName}</td>
                    <td>
                      <span className={`status-pill ${row.isActive ? 'status-validated' : 'status-voided'}`}>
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

      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={isNew ? 'Nuevo gasto periódico' : 'Editar gasto periódico'}
      >
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={(e) => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Descripción</label>
          <input className="input" type="text" value={description} onChange={(e) => setDescription(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Importe (€)</label>
          <input
            className="input"
            type="number"
            value={amount}
            onChange={(e) => handleAmountChange(Number(e.target.value))}
            min={0}
            step={0.01}
          />
        </div>
        <div className="form-group">
          <label>Periodicidad</label>
          <select className="select" value={periodicity} onChange={(e) => setPeriodicity(e.target.value)}>
            <option value="Weekly">Semanal</option>
            <option value="Monthly">Mensual</option>
            <option value="Quarterly">Trimestral</option>
            <option value="Yearly">Anual</option>
          </select>
        </div>
        <div className="form-group">
          <label>Próxima fecha</label>
          <input className="input" type="date" value={nextDate} onChange={(e) => setNextDate(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Categoría</label>
          <select className="select" value={categoryId} onChange={(e) => setCategoryId(Number(e.target.value))}>
            <option value={0}>— Seleccionar —</option>
            {categories.map((c) => (
              <option key={c.id} value={c.id}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
        <div className="form-group">
          <label className="checkbox-label">
            <input type="checkbox" checked={peIsActive} onChange={(e) => setPeIsActive(e.target.checked)} />
            Activo
          </label>
        </div>

        {renderSplitEditor('expense', expenseSplits, 'Reparto de gastos')}
        {renderSplitEditor('contribution', contributionSplits, 'Reparto de aportaciones')}

        <div className="form-actions">
          <button className="btn btn-primary" onClick={handleSave}>
            Guardar
          </button>
          {!isNew && (
            <button className="btn btn-danger" onClick={handleDelete}>
              Eliminar
            </button>
          )}
          <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>
            Cancelar
          </button>
        </div>
      </Drawer>
    </>
  );
}

function emptySplit(): PeriodicExpenseSplitDto {
  return { memberId: 0, percentage: 0, amount: 0 };
}

// ── Telegram bot settings tab ────────────────────────────────────────────────
function TelegramBotTab() {
  const [botToken, setBotToken] = useState('');
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  const fetchSettings = useCallback(async () => {
    try {
      const result = await settingsApi.getAll();
      const tokenSetting = result.settings.find(s => s.key === 'Telegram:BotToken');
      setBotToken(tokenSetting?.value ?? '');
    } catch {
      toast.error('Error al cargar la configuración de Telegram');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchSettings(); }, [fetchSettings]);

  const handleSave = async () => {
    setSaving(true);
    try {
      await settingsApi.update({
        settings: [{ key: 'Telegram:BotToken', value: botToken }],
      });
      toast.success('Configuración de Telegram guardada');
    } catch {
      toast.error('Error al guardar la configuración de Telegram');
    } finally {
      setSaving(false);
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <div className="card">
      <div className="card-header">
        <Icon name="telegram" size={16} style={{ color: 'var(--ink-3)' }} />
        <h2 className="card-title">Bot de Telegram</h2>
      </div>
      <div className="card-body">
        <div className="form-group">
          <label>Bot Token</label>
          <input
            className="input"
            type="password"
            value={botToken}
            onChange={e => setBotToken(e.target.value)}
            placeholder="Token del bot de Telegram"
            disabled={saving}
          />
          <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
            Obtén el token desde @BotFather en Telegram.
          </small>
        </div>
        <div className="form-actions">
          <button className="btn btn-primary" onClick={handleSave} disabled={saving}>
            {saving ? 'Guardando…' : 'Guardar'}
          </button>
        </div>
      </div>
    </div>
  );
}

// ── General settings tab ─────────────────────────────────────────────────────

interface ServiceConfigState {
  provider: string;
  apiKey: string;
  model: string;
  baseUrl: string;
}

function GeneralSettingsTab() {
  // Vision AI state
  const [vision, setVision] = useState<ServiceConfigState>({
    provider: '',
    apiKey: '',
    model: '',
    baseUrl: '',
  });
  // Statement Format AI state
  const [statementFormat, setStatementFormat] = useState<ServiceConfigState>({
    provider: '',
    apiKey: '',
    model: '',
    baseUrl: '',
  });
  const [ticketImagePath, setTicketImagePath] = useState('');

  // Catalogs
  const [visionCatalog, setVisionCatalog] = useState<ServiceCatalogEntry[]>([]);
  const [textCatalog, setTextCatalog] = useState<ServiceCatalogEntry[]>([]);

  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);

  const fetchAll = useCallback(async () => {
    try {
      const [settingsResult, visionEntries, textEntries] = await Promise.all([
        settingsApi.getAll(),
        serviceCatalog.getVisionProviders(),
        serviceCatalog.getTextProviders(),
      ]);
      const get = (key: string) => settingsResult.settings.find(s => s.key === key)?.value ?? '';
      setVision({
        provider: get('Vision:Provider') || 'groq',
        apiKey: get('Vision:ApiKey'),
        model: get('Vision:Model'),
        baseUrl: get('Vision:BaseUrl'),
      });
      setStatementFormat({
        provider: get('StatementFormat:Provider') || 'groq',
        apiKey: get('StatementFormat:ApiKey'),
        model: get('StatementFormat:Model'),
        baseUrl: get('StatementFormat:BaseUrl'),
      });
      setTicketImagePath(get('Storage:TicketImagePath'));
      setVisionCatalog(visionEntries);
      setTextCatalog(textEntries);
    } catch {
      toast.error('Error al cargar los ajustes generales');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchAll(); }, [fetchAll]);

  const handleSave = async () => {
    setSaving(true);
    try {
      await settingsApi.update({
        settings: [
          { key: 'Vision:Provider', value: vision.provider },
          { key: 'Vision:ApiKey', value: vision.apiKey },
          { key: 'Vision:Model', value: vision.model },
          { key: 'Vision:BaseUrl', value: vision.baseUrl },
          { key: 'StatementFormat:Provider', value: statementFormat.provider },
          { key: 'StatementFormat:ApiKey', value: statementFormat.apiKey },
          { key: 'StatementFormat:Model', value: statementFormat.model },
          { key: 'StatementFormat:BaseUrl', value: statementFormat.baseUrl },
          { key: 'Storage:TicketImagePath', value: ticketImagePath },
        ],
      });
      toast.success('Ajustes generales guardados');
    } catch {
      toast.error('Error al guardar los ajustes generales');
    } finally {
      setSaving(false);
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <ServiceProviderCard
        title="Vision IA"
        icon="eye"
        description="Proveedor de IA para el análisis y extracción de datos de imágenes de tickets."
        config={vision}
        catalog={visionCatalog}
        service="vision"
        disabled={saving}
        onChange={(field, value) => setVision(prev => ({ ...prev, [field]: value }))}
        onProviderSelect={(entry) => setVision(prev => ({
          ...prev,
          provider: entry.id,
          model: prev.model || entry.model,
          baseUrl: prev.baseUrl || entry.baseUrl,
        }))}
      />

      <ServiceProviderCard
        title="IA de extractos bancarios"
        icon="fileText"
        description="Proveedor de IA para el formateo y procesamiento de extractos bancarios."
        config={statementFormat}
        catalog={textCatalog}
        service="text"
        disabled={saving}
        onChange={(field, value) => setStatementFormat(prev => ({ ...prev, [field]: value }))}
        onProviderSelect={(entry) => setStatementFormat(prev => ({
          ...prev,
          provider: entry.id,
          model: prev.model || entry.model,
          baseUrl: prev.baseUrl || entry.baseUrl,
        }))}
      />

      <div className="card">
        <div className="card-header">
          <Icon name="folder" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Almacenamiento</h2>
        </div>
        <div className="card-body">
          <div className="form-group">
            <label>Ruta de almacenamiento de imágenes</label>
            <input
              className="input"
              type="text"
              value={ticketImagePath}
              onChange={e => setTicketImagePath(e.target.value)}
              placeholder="/path/to/ticket-images"
              disabled={saving}
            />
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Ruta en el servidor donde se almacenan las imágenes de los tickets.
            </small>
          </div>
        </div>
      </div>

      <div style={{ marginTop: 16 }}>
        <button className="btn btn-primary" onClick={handleSave} disabled={saving}>
          {saving ? 'Guardando…' : 'Guardar todos los ajustes'}
        </button>
      </div>
    </>
  );
}

// ── Reusable service provider card ───────────────────────────────────────────
function ServiceProviderCard({
  title,
  icon,
  description,
  config,
  catalog,
  service,
  disabled,
  onChange,
  onProviderSelect,
}: {
  title: string;
  icon: string;
  description: string;
  config: ServiceConfigState;
  catalog: ServiceCatalogEntry[];
  service: 'vision' | 'text';
  disabled: boolean;
  onChange: (field: keyof ServiceConfigState, value: string) => void;
  onProviderSelect: (entry: ServiceCatalogEntry) => void;
}) {
  const [testing, setTesting] = useState(false);
  const selectedCatalogEntry = catalog.find(e => e.id === config.provider);
  const isCli = selectedCatalogEntry?.kind === 'Cli';

  const handleTestConnection = async () => {
    setTesting(true);
    try {
      const result = await serviceCatalog.testConnection({
        service,
        provider: config.provider,
        apiKey: isCli ? undefined : config.apiKey,
        model: config.model || undefined,
        baseUrl: config.baseUrl || undefined,
      });
      if (result.success) {
        toast.success(`✓ Conexión exitosa (${result.latencyMs}ms)`);
      } else {
        toast.error(`✗ Error: ${result.error ?? 'Error desconocido'}`);
      }
    } catch (err) {
      toast.error(`✗ Error: ${err instanceof Error ? err.message : 'Error de conexión'}`);
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="card" style={{ marginBottom: 16 }}>
      <div className="card-header">
        <Icon name={icon} size={16} style={{ color: 'var(--ink-3)' }} />
        <h2 className="card-title">{title}</h2>
      </div>
      <div className="card-body">
        <p style={{ fontSize: 13, color: 'var(--ink-3)', marginTop: 0, marginBottom: 12 }}>
          {description}
        </p>

        {/* Provider combo */}
        <div className="form-group">
          <label>Proveedor</label>
          <select
            className="select"
            value={config.provider}
            onChange={e => {
              const entry = catalog.find(c => c.id === e.target.value);
              if (entry) onProviderSelect(entry);
              else onChange('provider', e.target.value);
            }}
            disabled={disabled}
          >
            {catalog.length === 0 && (
              <option value="">Sin proveedores configurados</option>
            )}
            {catalog.map(entry => (
              <option key={entry.id} value={entry.id}>{entry.name}</option>
            ))}
          </select>
          {selectedCatalogEntry && (
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Modelo por defecto: {selectedCatalogEntry.model} · URL: {selectedCatalogEntry.baseUrl}
            </small>
          )}
        </div>

        {isCli ? (
          /* CLI providers authenticate out of band (the user's own already-logged-in CLI
             session/subscription) — no API key, model or base URL to configure here. */
          <div className="form-group">
            <label>Comando</label>
            <input className="input" type="text" value={selectedCatalogEntry?.command ?? ''} disabled readOnly />
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Se ejecuta como proceso local no interactivo con la sesión/suscripción ya autenticada del propio CLI — sin API key. Debe estar instalado y en el PATH del servidor.
            </small>
          </div>
        ) : (
          <>
            {/* API Key */}
            <div className="form-group">
              <label>API Key</label>
              <input
                className="input"
                type="password"
                value={config.apiKey}
                onChange={e => onChange('apiKey', e.target.value)}
                placeholder="sk-…"
                disabled={disabled}
              />
            </div>

            {/* Model — editable, auto-filled from catalog */}
            <div className="form-group">
              <label>Modelo</label>
              <div style={{ display: 'flex', gap: 8 }}>
                <select
                  className="select"
                  style={{ flex: '0 0 auto', width: 40 }}
                  value=""
                  onChange={e => {
                    if (e.target.value) onChange('model', e.target.value);
                  }}
                  disabled={disabled}
                  title="Seleccionar del catálogo"
                >
                  <option value="">≡</option>
                  {catalog.filter(e => e.id === config.provider).map(entry => (
                    <option key={entry.model} value={entry.model}>{entry.model}</option>
                  ))}
                </select>
                <input
                  className="input"
                  type="text"
                  value={config.model}
                  onChange={e => onChange('model', e.target.value)}
                  placeholder={selectedCatalogEntry?.model ?? 'modelo'}
                  disabled={disabled}
                  style={{ flex: 1 }}
                />
              </div>
              <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
                Dejar vacío para usar el modelo por defecto del catálogo.
              </small>
            </div>

            {/* Base URL — editable, auto-filled from catalog */}
            <div className="form-group">
              <label>URL base</label>
              <input
                className="input"
                type="text"
                value={config.baseUrl}
                onChange={e => onChange('baseUrl', e.target.value)}
                placeholder={selectedCatalogEntry?.baseUrl ?? 'https://api.example.com/v1'}
                disabled={disabled}
              />
              <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
                Dejar vacío para usar la URL por defecto del catálogo.
              </small>
            </div>
          </>
        )}

        {/* Test connection button */}
        <div style={{ marginTop: 12 }}>
          <button
            className="btn btn-secondary btn-sm"
            onClick={handleTestConnection}
            disabled={disabled || testing || (!isCli && !config.apiKey.trim())}
          >
            {testing ? 'Probando…' : 'Probar conexión'}
          </button>
        </div>
      </div>
    </div>
  );
}

// ── Helper: format file size ─────────────────────────────────────────────────
function formatFileSize(bytes: number): string {
  if (bytes < 1024 * 1024) {
    return `${(bytes / 1024).toFixed(1)} KB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

// ── Backups: programación en lenguaje natural (Frecuencia + Hora) ───────────
// La API espera una expresión cron (Quartz: seg min hora día mes día-semana),
// pero nadie sin perfil técnico sabe leer "0 0 3 * * ?". Construimos el cron
// internamente a partir de Frecuencia/Hora/Día y lo dejamos visible solo como
// detalle avanzado opcional.
type BackupFrequency = 'daily' | 'weekly' | 'monthly';

const BACKUP_WEEKDAY_LABELS: Record<string, string> = {
  '1': 'Lunes', '2': 'Martes', '3': 'Miércoles', '4': 'Jueves', '5': 'Viernes', '6': 'Sábado', '7': 'Domingo',
};

function buildCronExpression(frequency: BackupFrequency, weekday: string, monthDay: string, hour: string): string {
  const [h, m] = (hour || '03:00').split(':');
  if (frequency === 'weekly') return `0 ${m} ${h} ? * ${weekday}`;
  if (frequency === 'monthly') return `0 ${m} ${h} ${monthDay} * ?`;
  return `0 ${m} ${h} * * ?`;
}

interface ParsedBackupCron {
  frequency: BackupFrequency;
  weekday: string;
  monthDay: string;
  hour: string;
}

// Interpreta en modo best-effort un cron guardado con uno de los tres patrones
// simples que generamos. Un cron configurado a mano con otra forma no coincide
// y devuelve null: en ese caso no inventamos un equivalente, mostramos el cron
// real tal cual en el detalle avanzado.
function parseCronExpression(cron: string): ParsedBackupCron | null {
  const pad = (v: string) => v.padStart(2, '0');
  const daily = cron.trim().match(/^0 (\d{1,2}) (\d{1,2}) \* \* \?$/);
  if (daily) {
    const [, m, h] = daily;
    return { frequency: 'daily', weekday: '1', monthDay: '1', hour: `${pad(h)}:${pad(m)}` };
  }
  const weekly = cron.trim().match(/^0 (\d{1,2}) (\d{1,2}) \? \* ([1-7])$/);
  if (weekly) {
    const [, m, h, d] = weekly;
    return { frequency: 'weekly', weekday: d, monthDay: '1', hour: `${pad(h)}:${pad(m)}` };
  }
  const monthly = cron.trim().match(/^0 (\d{1,2}) (\d{1,2}) (\d{1,2}) \* \?$/);
  if (monthly) {
    const [, m, h, d] = monthly;
    return { frequency: 'monthly', weekday: '1', monthDay: d, hour: `${pad(h)}:${pad(m)}` };
  }
  return null;
}

// ── Seed (Datos de ejemplo) Tab ──────────────────────────────────────────────
const RESET_CONFIRM_WORD = 'REINICIAR';

function seedErrorMessage(err: unknown, fallback: string): string {
  const msg = err instanceof Error ? err.message : '';
  if (msg.includes('403')) return 'Solo el administrador puede hacer esto';
  return msg || fallback;
}

function formatInserted(inserted: Record<string, number>): string {
  const parts = Object.entries(inserted)
    .filter(([, n]) => n > 0)
    .map(([table, n]) => `${table}: ${n}`);
  return parts.length > 0 ? parts.join(', ') : 'sin cambios (ya existía)';
}

function SeedTab() {
  const [status, setStatus] = useState<SeedStatusResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<'base' | 'demo' | 'reset' | null>(null);
  const [lastResult, setLastResult] = useState<string | null>(null);
  const [confirmText, setConfirmText] = useState('');

  const fetchStatus = useCallback(async () => {
    try {
      setStatus(await seedApi.status());
    } catch (err) {
      toast.error(seedErrorMessage(err, 'Error al cargar el estado de los datos'));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchStatus(); }, [fetchStatus]);

  const handleLoadBase = async () => {
    setBusy('base');
    try {
      const result = await seedApi.loadBase();
      const summary = formatInserted(result.inserted);
      setLastResult(`Datos base: ${summary}`);
      toast.success('Datos base cargados');
      fetchStatus();
    } catch (err) {
      toast.error(seedErrorMessage(err, 'Error al cargar los datos base'));
    } finally {
      setBusy(null);
    }
  };

  const handleLoadDemo = async () => {
    setBusy('demo');
    try {
      const result = await seedApi.loadDemo();
      const summary = formatInserted(result.inserted);
      setLastResult(`Datos de simulacro: ${summary}`);
      toast.success('Datos de simulacro cargados');
      fetchStatus();
    } catch (err) {
      const msg = err instanceof Error ? err.message : '';
      if (msg.includes('409')) {
        toast.error('Los datos de simulacro ya estaban cargados');
        fetchStatus();
      } else {
        toast.error(seedErrorMessage(err, 'Error al cargar los datos de simulacro'));
      }
    } finally {
      setBusy(null);
    }
  };

  const handleReset = async () => {
    setBusy('reset');
    try {
      const result = await seedApi.reset(confirmText);
      toast.success(`Base de datos reiniciada. Copia previa: ${result.backup}`);
      setLastResult(null);
      setConfirmText('');
      fetchStatus();
    } catch (err) {
      toast.error(seedErrorMessage(err, 'Error al reiniciar la base de datos'));
    } finally {
      setBusy(null);
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  const yesNo = (v: boolean | undefined) => (v ? 'Sí' : 'No');

  return (
    <>
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="card-header">
          <Icon name="settings" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Datos de ejemplo</h2>
        </div>
        <div className="card-body">
          <p style={{ color: 'var(--ink-3)', marginTop: 0 }}>
            Facilita la configuración inicial o permite evaluar la aplicación sin cargar datos reales.
          </p>
          <ul style={{ margin: '0 0 16px', paddingLeft: 18 }}>
            <li>Datos base cargados: <strong>{yesNo(status?.baseLoaded)}</strong></li>
            <li>Datos de simulacro cargados: <strong>{yesNo(status?.demoLoaded)}</strong></li>
          </ul>

          <div className="form-group">
            <button className="btn btn-primary" onClick={handleLoadBase} disabled={busy !== null}>
              {busy === 'base' ? 'Cargando…' : 'Cargar datos base'}
            </button>
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Categorías, artículos, equivalencias y prompts por defecto. Se puede repetir sin duplicar datos.
            </small>
          </div>

          <div className="form-group">
            <button
              className="btn btn-primary"
              onClick={handleLoadDemo}
              disabled={busy !== null || status?.demoLoaded === true}
            >
              {busy === 'demo' ? 'Cargando…' : 'Cargar datos de simulacro'}
            </button>
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Miembros, bancos, proveedores, locales y tickets de ejemplo, para evaluar la aplicación sin datos reales.
              {status?.demoLoaded ? ' Ya están cargados; reinicia la base de datos para volver a cargarlos.' : ''}
            </small>
          </div>

          {lastResult && (
            <small style={{ display: 'block', color: 'var(--ink-2)' }}>{lastResult}</small>
          )}
        </div>
      </div>

      <div className="card" style={{ borderColor: 'var(--danger, #c0392b)' }}>
        <div className="card-header">
          <Icon name="alert" size={16} style={{ color: 'var(--danger, #c0392b)' }} />
          <h2 className="card-title">Zona de peligro</h2>
        </div>
        <div className="card-body">
          <h3 style={{ marginTop: 0 }}>Reiniciar base de datos</h3>
          <p style={{ color: 'var(--ink-3)' }}>
            Se eliminan todos los datos (tickets, miembros, bancos, categorías, artículos…) excepto el
            administrador y los ajustes. Antes se crea automáticamente una copia de seguridad.
          </p>
          <div className="form-group">
            <label htmlFor="seed-reset-confirm">
              Escribe <strong>{RESET_CONFIRM_WORD}</strong> para confirmar
            </label>
            <input
              id="seed-reset-confirm"
              className="input"
              type="text"
              style={{ maxWidth: 240 }}
              value={confirmText}
              onChange={e => setConfirmText(e.target.value)}
              placeholder={RESET_CONFIRM_WORD}
              autoComplete="off"
              disabled={busy !== null}
            />
          </div>
          <button
            className="btn btn-danger"
            onClick={handleReset}
            disabled={busy !== null || confirmText !== RESET_CONFIRM_WORD}
          >
            {busy === 'reset' ? 'Reiniciando…' : 'Reiniciar base de datos'}
          </button>
        </div>
      </div>
    </>
  );
}

// ── Backups (Copias de seguridad) Tab ────────────────────────────────────────
function BackupsTab() {
  const [backups, setBackups] = useState<BackupInfoDto[]>([]);
  const [status, setStatus] = useState<BackupStatusResponse | null>(null);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [triggering, setTriggering] = useState(false);
  const [restoring, setRestoring] = useState<string | null>(null);

  // Settings form state
  const [enabled, setEnabled] = useState(false);
  const [cronExpression, setCronExpression] = useState('0 0 3 * * ?');
  const [frequency, setFrequency] = useState<BackupFrequency>('daily');
  const [weekday, setWeekday] = useState('1');
  const [monthDay, setMonthDay] = useState('1');
  const [hour, setHour] = useState('03:00');
  // true cuando el cron guardado no coincide con ninguno de los 3 patrones simples
  // (p.ej. configurado a mano con una expresión más compleja)
  const [cronUnrecognized, setCronUnrecognized] = useState(false);
  const [directory, setDirectory] = useState('./backups/');
  const [retentionDays, setRetentionDays] = useState(30);
  const [telegramChannelId, setTelegramChannelId] = useState('');

  const fetchData = useCallback(async () => {
    try {
      const [settingsResult, statusResult, listResult] = await Promise.all([
        backupsApi.getSettings(),
        backupsApi.getStatus(),
        backupsApi.list(),
      ]);
      setStatus(statusResult);
      setBackups(listResult.backups);
      setEnabled(settingsResult.enabled);
      setCronExpression(settingsResult.cronExpression);
      const parsedCron = parseCronExpression(settingsResult.cronExpression);
      if (parsedCron) {
        setFrequency(parsedCron.frequency);
        setWeekday(parsedCron.weekday);
        setMonthDay(parsedCron.monthDay);
        setHour(parsedCron.hour);
        setCronUnrecognized(false);
      } else {
        // No coincide con Diario/Semanal/Mensual: caemos a Diario 03:00 en los
        // controles simples, pero sin pisar `cronExpression` (el valor real
        // guardado se sigue mostrando en el detalle avanzado y se reenviaría
        // tal cual si el usuario guarda sin tocar los controles de abajo).
        setFrequency('daily');
        setWeekday('1');
        setMonthDay('1');
        setHour('03:00');
        setCronUnrecognized(true);
      }
      setDirectory(settingsResult.directory);
      setRetentionDays(settingsResult.retentionDays);
      setTelegramChannelId(settingsResult.telegramChannelId ?? '');
    } catch {
      toast.error('Error al cargar las copias de seguridad');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  // Cada cambio en los controles simples recalcula `cronExpression` al vuelo
  // (es el valor real que se envía a la API) y limpia el aviso de "no
  // reconocido", ya que a partir de aquí el cron vuelve a coincidir con uno
  // de los 3 patrones simples.
  const handleFrequencyChange = (value: BackupFrequency) => {
    setFrequency(value);
    setCronExpression(buildCronExpression(value, weekday, monthDay, hour));
    setCronUnrecognized(false);
  };
  const handleWeekdayChange = (value: string) => {
    setWeekday(value);
    setCronExpression(buildCronExpression(frequency, value, monthDay, hour));
    setCronUnrecognized(false);
  };
  const handleMonthDayChange = (value: string) => {
    setMonthDay(value);
    setCronExpression(buildCronExpression(frequency, weekday, value, hour));
    setCronUnrecognized(false);
  };
  const handleHourChange = (value: string) => {
    setHour(value);
    setCronExpression(buildCronExpression(frequency, weekday, monthDay, value));
    setCronUnrecognized(false);
  };

  const handleSaveSettings = async () => {
    setSaving(true);
    try {
      await backupsApi.updateSettings({
        enabled,
        cronExpression,
        directory,
        retentionDays,
        telegramChannelId: telegramChannelId || null,
      });
      toast.success('Ajustes de copias de seguridad guardados');
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar los ajustes');
    } finally {
      setSaving(false);
    }
  };

  const handleTriggerBackup = async () => {
    setTriggering(true);
    try {
      const result = await backupsApi.trigger();
      toast.success(`Copia creada: ${result.filename}`);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al crear la copia de seguridad');
    } finally {
      setTriggering(false);
    }
  };

  const handleRestore = async (filename: string, date: string) => {
    const formattedDate = new Date(date).toLocaleDateString('es-ES');
    if (!confirm(`¿Restaurar copia del ${formattedDate}? Esto reemplazará todos los datos actuales.`)) return;
    setRestoring(filename);
    try {
      await backupsApi.restore(filename);
      toast.success('Copia de seguridad restaurada correctamente');
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al restaurar la copia de seguridad');
    } finally {
      setRestoring(null);
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      {/* Settings card */}
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="card-header">
          <Icon name="settings" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Programación de copias</h2>
        </div>
        <div className="card-body">
          <div className="form-group">
            <label className="checkbox-label">
              <input
                type="checkbox"
                checked={enabled}
                onChange={e => setEnabled(e.target.checked)}
                disabled={saving}
              />
              Backup automático habilitado
            </label>
          </div>
          <div className="form-group">
            <label>Frecuencia</label>
            <div style={{ display: 'flex', gap: 12, flexWrap: 'wrap' }}>
              <select
                className="select"
                style={{ maxWidth: 160 }}
                value={frequency}
                onChange={e => handleFrequencyChange(e.target.value as BackupFrequency)}
                disabled={saving}
              >
                <option value="daily">Diario</option>
                <option value="weekly">Semanal</option>
                <option value="monthly">Mensual</option>
              </select>
              {frequency === 'weekly' && (
                <select
                  className="select"
                  style={{ maxWidth: 160 }}
                  value={weekday}
                  onChange={e => handleWeekdayChange(e.target.value)}
                  disabled={saving}
                  aria-label="Día de la semana"
                >
                  {Object.entries(BACKUP_WEEKDAY_LABELS).map(([v, l]) => (
                    <option key={v} value={v}>{l}</option>
                  ))}
                </select>
              )}
              {frequency === 'monthly' && (
                <select
                  className="select"
                  style={{ maxWidth: 120 }}
                  value={monthDay}
                  onChange={e => handleMonthDayChange(e.target.value)}
                  disabled={saving}
                  aria-label="Día del mes"
                >
                  {Array.from({ length: 28 }, (_, i) => i + 1).map(d => (
                    <option key={d} value={String(d)}>{d}</option>
                  ))}
                </select>
              )}
              <input
                className="input"
                style={{ maxWidth: 140 }}
                type="time"
                value={hour}
                onChange={e => handleHourChange(e.target.value)}
                disabled={saving}
                aria-label="Hora"
              />
            </div>
            {cronUnrecognized && (
              <small style={{ color: 'var(--warn)', marginTop: 4, display: 'flex', alignItems: 'center', gap: 4 }}>
                <Icon name="alert" size={12} style={{ color: 'var(--warn)' }} />
                No se pudo interpretar la programación guardada, revisá el detalle avanzado.
              </small>
            )}
            <details style={{ marginTop: 8 }}>
              <summary style={{ color: 'var(--ink-3)', cursor: 'pointer', fontSize: 12.5 }}>
                Ver expresión cron (avanzado)
              </summary>
              <code style={{ display: 'block', marginTop: 6, fontSize: 12.5 }}>{cronExpression}</code>
            </details>
          </div>
          <div className="form-group">
            <label>Directorio de backups</label>
            <input
              className="input"
              type="text"
              value={directory}
              onChange={e => setDirectory(e.target.value)}
              placeholder="./backups/"
              disabled={saving}
            />
          </div>
          <div className="form-group">
            <label>Días de retención</label>
            <input
              className="input"
              type="number"
              value={retentionDays}
              onChange={e => setRetentionDays(Number(e.target.value))}
              min={1}
              disabled={saving}
            />
          </div>
          <div className="form-group">
            <label>Canal de Telegram para backups</label>
            <input
              className="input"
              type="text"
              value={telegramChannelId}
              onChange={e => setTelegramChannelId(e.target.value)}
              placeholder="ID del chat/canal (ej: -1001234567890)"
              disabled={saving}
            />
            <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
              Si se indica, cada copia programada se sube también como documento a este chat/canal vía el bot.
              Para recuperar una copia, envía o reenvía el archivo backup_*.zip al bot — quedará disponible
              en la lista de abajo para restaurarla.
            </small>
          </div>
          <div className="form-actions">
            <button className="btn btn-primary" onClick={handleSaveSettings} disabled={saving}>
              {saving ? 'Guardando…' : 'Guardar ajustes'}
            </button>
          </div>
        </div>
      </div>

      {/* Manual trigger card */}
      <div className="card" style={{ marginBottom: 16 }}>
        <div className="card-header">
          <Icon name="refresh" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Copia manual</h2>
        </div>
        <div className="card-body" style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
          <button
            className="btn btn-primary btn-sm"
            onClick={handleTriggerBackup}
            disabled={triggering}
          >
            {triggering ? 'Creando copia…' : 'Crear copia de seguridad ahora'}
          </button>

          {/* Status indicator */}
          {status && (
            <div style={{ fontSize: 13, color: 'var(--ink-3)' }}>
              {status.lastBackupDate ? (
                <>
                  <span>Última copia: {new Date(status.lastBackupDate).toLocaleString('es-ES')}</span>
                  <span style={{ marginLeft: 8 }}>
                    {status.lastSuccess ? (
                      <span style={{ color: 'var(--ok)' }}>✓ Correcta</span>
                    ) : (
                      <span style={{ color: 'var(--danger)' }}>✗ Fallida</span>
                    )}
                  </span>
                  {status.lastError && (
                    <span style={{ marginLeft: 8, color: 'var(--danger)' }} title={status.lastError}>
                      ({status.lastError})
                    </span>
                  )}
                </>
              ) : (
                <span>Sin copias registradas</span>
              )}
            </div>
          )}
        </div>
      </div>

      {/* Backups list card */}
      <div className="card">
        <div className="card-header">
          <Icon name="download" size={16} style={{ color: 'var(--ink-3)' }} />
          <h2 className="card-title">Copias disponibles</h2>
        </div>
        <div className="table-wrap">
          <table className="table">
            <thead>
              <tr>
                <th>Fecha</th>
                <th>Archivo</th>
                <th style={{ textAlign: 'right' }}>Tamaño</th>
                <th style={{ width: 120, textAlign: 'center' }}>Acciones</th>
              </tr>
            </thead>
            <tbody>
              {backups.length === 0 ? (
                <tr>
                  <td colSpan={4}>
                    <EmptyState icon="box" title="No hay copias de seguridad" />
                  </td>
                </tr>
              ) : (
                backups.map(b => (
                  <tr key={b.filename}>
                    <td className="td-mono cell-muted">
                      {new Date(b.date).toLocaleDateString('es-ES', {
                        year: 'numeric',
                        month: 'short',
                        day: 'numeric',
                        hour: '2-digit',
                        minute: '2-digit',
                      })}
                    </td>
                    <td className="text-xs cell-muted">{b.filename}</td>
                    <td className="td-numeric tabular">{formatFileSize(b.sizeBytes)}</td>
                    <td style={{ textAlign: 'center' }}>
                      <button
                        className="btn btn-secondary btn-sm"
                        onClick={() => handleRestore(b.filename, b.date)}
                        disabled={restoring === b.filename}
                      >
                        {restoring === b.filename ? 'Restaurando…' : 'Restaurar'}
                      </button>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </div>
    </>
  );
}

// ── Prompts MCP tab (specs/043-mcp-standard-prompts) ────────────────────────
function emptyArgument(): PromptArgumentDef {
  return { name: '', description: '', required: false };
}

function McpPromptsTab() {
  const [data, setData] = useState<McpPrompt[]>([]);
  const [loading, setLoading] = useState(true);
  const [selected, setSelected] = useState<McpPrompt | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [isNew, setIsNew] = useState(false);

  // Form state
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [content, setContent] = useState('');
  const [args, setArgs] = useState<PromptArgumentDef[]>([]);

  const fetchData = useCallback(async () => {
    try {
      setData(await mcpPromptsApi.list());
    } catch {
      toast.error('Error al cargar los prompts MCP');
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { fetchData(); }, [fetchData]);

  const openNew = () => {
    setIsNew(true);
    setSelected(null);
    setName('');
    setDescription('');
    setContent('');
    setArgs([]);
    setDrawerOpen(true);
  };

  const openEdit = (row: McpPrompt) => {
    setIsNew(false);
    setSelected(row);
    setName(row.name);
    setDescription(row.description ?? '');
    setContent(row.content);
    setArgs(row.arguments.length > 0 ? row.arguments : []);
    setDrawerOpen(true);
  };

  const updateArg = (index: number, field: keyof PromptArgumentDef, value: string | boolean) => {
    setArgs(args.map((a, i) => (i === index ? { ...a, [field]: value } : a)));
  };

  const handleSave = async () => {
    const input: PromptInput = {
      name,
      description: description || null,
      content,
      arguments: args.filter(a => a.name.trim() !== ''),
    };
    try {
      if (isNew) {
        await mcpPromptsApi.create(input);
        toast.success('Prompt creado');
      } else if (selected) {
        await mcpPromptsApi.update(selected.id, input);
        toast.success('Prompt actualizado');
      }
      setDrawerOpen(false);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al guardar el prompt');
    }
  };

  const handleToggleVisibility = async (row: McpPrompt) => {
    try {
      await mcpPromptsApi.setVisibility(row.id, !row.isPublic);
      toast.success(row.isPublic ? 'Prompt marcado como privado' : 'Prompt marcado como público');
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al cambiar la visibilidad');
    }
  };

  const handleRestore = async () => {
    if (!selected || !confirm('¿Restaurar este prompt a su contenido de fábrica? Se perderán los cambios.')) return;
    try {
      const restored = await mcpPromptsApi.restore(selected.id);
      toast.success('Prompt restaurado a su versión de fábrica');
      setContent(restored.content);
      setSelected(restored);
      fetchData();
    } catch (err) {
      toast.error(err instanceof Error ? err.message : 'Error al restaurar el prompt');
    }
  };

  if (loading) return <div className="page-loading">Cargando...</div>;

  return (
    <>
      <div className="toolbar">
        <div className="toolbar-spacer" />
        <button className="btn btn-primary btn-sm" onClick={openNew}>
          <Icon name="plus" size={14} style={{ marginRight: 4 }} /> Nuevo prompt
        </button>
      </div>

      <div className="table-wrap">
        <table className="table">
          <thead>
            <tr>
              <th>Nombre</th>
              <th>Descripción</th>
              <th>Origen</th>
              <th>Visibilidad</th>
              <th style={{ width: 40 }}></th>
            </tr>
          </thead>
          <tbody>
            {data.length === 0 ? (
              <tr>
                <td colSpan={5}>
                  <EmptyState icon="fileText" title="Sin prompts MCP" action={{ label: 'Nuevo prompt', onClick: openNew }} />
                </td>
              </tr>
            ) : (
              data.map(row => {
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
                  <td className="cell-strong td-mono">{row.name}</td>
                  <td className="cell-muted text-xs">{row.description ?? '—'}</td>
                  <td className="cell-muted text-xs">{row.isFactory ? 'De fábrica' : 'Personalizado'}</td>
                  <td>
                    <button
                      type="button"
                      className={`status-pill ${row.isPublic ? 'status-validated' : 'status-voided'}`}
                      style={{ border: 'none', cursor: 'pointer' }}
                      onClick={e => { e.stopPropagation(); handleToggleVisibility(row); }}
                    >
                      {row.isPublic ? 'Público' : 'Privado'}
                    </button>
                  </td>
                  <td><Icon name="chevronRight" size={14} style={{ color: 'var(--ink-3)' }} /></td>
                </tr>
                );
              })
            )}
          </tbody>
        </table>
      </div>

      <Drawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title={isNew ? 'Nuevo prompt MCP' : 'Editar prompt MCP'}
      >
        <div className="form-group">
          <label>Nombre</label>
          <input className="input" type="text" value={name} onChange={e => setName(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Descripción</label>
          <input className="input" type="text" value={description} onChange={e => setDescription(e.target.value)} />
        </div>
        <div className="form-group">
          <label>Contenido</label>
          <textarea
            className="input"
            rows={8}
            value={content}
            onChange={e => setContent(e.target.value)}
          />
          <small style={{ color: 'var(--ink-3)', marginTop: 4, display: 'block' }}>
            Usa {'{{nombreArgumento}}'} para referenciar un argumento de los de abajo.
          </small>
        </div>

        <div className="form-group">
          <label>Argumentos</label>
          {args.map((arg, i) => (
            <div key={i} style={{ display: 'flex', gap: '0.5rem', marginBottom: '0.25rem', alignItems: 'center' }}>
              <input
                className="input"
                type="text"
                placeholder="nombre"
                value={arg.name}
                onChange={e => updateArg(i, 'name', e.target.value)}
                style={{ flex: 1 }}
              />
              <input
                className="input"
                type="text"
                placeholder="descripción"
                value={arg.description ?? ''}
                onChange={e => updateArg(i, 'description', e.target.value)}
                style={{ flex: 2 }}
              />
              <label className="checkbox-label" style={{ whiteSpace: 'nowrap' }}>
                <input
                  type="checkbox"
                  checked={arg.required}
                  onChange={e => updateArg(i, 'required', e.target.checked)}
                />
                Obligatorio
              </label>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => setArgs(args.filter((_, idx) => idx !== i))}
                style={{ padding: '0.2rem 0.5rem' }}
              >
                ✕
              </button>
            </div>
          ))}
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={() => setArgs([...args, emptyArgument()])}
            style={{ marginTop: '0.25rem' }}
          >
            + Añadir argumento
          </button>
        </div>

        <div className="form-actions">
          <button className="btn btn-primary" onClick={handleSave}>
            Guardar
          </button>
          {!isNew && selected?.hasFactoryOriginal && (
            <button className="btn btn-secondary" onClick={handleRestore}>
              Restaurar a fábrica
            </button>
          )}
          <button className="btn btn-secondary" onClick={() => setDrawerOpen(false)}>
            Cancelar
          </button>
        </div>
      </Drawer>
    </>
  );
}
