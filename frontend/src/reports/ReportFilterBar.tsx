import { useEffect, useState } from 'react';
import { categories, providers, genericArticles, members, bankAccounts, locations } from '../api/client';
import type {
  CategoryResponse,
  ProviderResponse,
  GenericArticleResponse,
  MemberResponse,
  BankAccountResponse,
  LocationResponse,
  ReportFilterParams,
} from '../api/types';

// specs/041-common-report-filters (US1, FR-001/FR-008): las 15 dimensiones del filtro común.
// Cada página de informe pasa el subconjunto que le aplica vía `fields` — un control que no
// aparece en `fields` nunca se renderiza, pero su valor (si venía de la URL, ver
// `useReportFilters`) se sigue conservando para cuando el usuario navegue a un informe donde sí
// aplique (FR-005).
export type ReportFilterField = keyof Omit<ReportFilterParams, 'fromDate' | 'toDate'>;

interface ReportFilterBarProps {
  value: ReportFilterParams;
  onChange: (next: ReportFilterParams) => void;
  fields: ReportFilterField[];
  onReset: () => void;
}

export default function ReportFilterBar({ value, onChange, fields, onReset }: ReportFilterBarProps) {
  const [categoryList, setCategoryList] = useState<CategoryResponse[]>([]);
  const [providerList, setProviderList] = useState<ProviderResponse[]>([]);
  const [articleList, setArticleList] = useState<GenericArticleResponse[]>([]);
  const [memberList, setMemberList] = useState<MemberResponse[]>([]);
  const [accountList, setAccountList] = useState<BankAccountResponse[]>([]);
  const [locationList, setLocationList] = useState<LocationResponse[]>([]);

  useEffect(() => {
    // Solo se piden los catálogos que este informe realmente puede filtrar — evita tráfico
    // innecesario en informes con pocos filtros aplicables.
    if (fields.includes('categoryId')) categories.getAll().then(setCategoryList).catch(() => {});
    if (fields.includes('providerId') || fields.includes('establishmentType')) {
      providers.getAll().then(setProviderList).catch(() => {});
    }
    if (fields.includes('genericArticleId')) genericArticles.getAll().then(setArticleList).catch(() => {});
    if (fields.includes('payerMemberId') || fields.includes('incomeRecipientMemberId') || fields.includes('expenseBeneficiaryMemberId')) {
      members.getAll().then(setMemberList).catch(() => {});
    }
    if (fields.includes('accountId')) bankAccounts.getAll().then(setAccountList).catch(() => {});
    if (fields.includes('locationId')) locations.getAll().then(setLocationList).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fields.join(',')]);

  const set = <K extends keyof ReportFilterParams>(key: K, raw: string) => {
    const next = { ...value };
    if (raw === '') {
      delete next[key];
    } else if (key === 'productText' || key === 'movementType' || key === 'establishmentType' || key === 'origin' || key === 'validationStatus' || key === 'reconciliationStatus' || key === 'groupBy') {
      (next as Record<string, unknown>)[key] = raw;
    } else {
      (next as Record<string, unknown>)[key] = Number(raw);
    }
    onChange(next);
  };

  const establishmentTypes = Array.from(new Set(providerList.map(p => p.type).filter((t): t is string => !!t)));

  const activeCount = Object.keys(value).filter(k => k !== 'fromDate' && k !== 'toDate' && k !== 'groupBy').length;

  return (
    <div className="report-filter-bar">
      {fields.includes('movementType') && (
        <select value={value.movementType ?? ''} onChange={e => set('movementType', e.target.value)} aria-label="Tipo de movimiento">
          <option value="">Tipo: todos</option>
          <option value="Gasto">Gasto</option>
          <option value="Ingreso">Ingreso</option>
        </select>
      )}
      {fields.includes('payerMemberId') && (
        <select value={value.payerMemberId ?? ''} onChange={e => set('payerMemberId', e.target.value)} aria-label="Pagador">
          <option value="">Pagador: todos</option>
          {memberList.map(m => <option key={m.id} value={m.id}>{m.name}</option>)}
        </select>
      )}
      {fields.includes('incomeRecipientMemberId') && (
        <select value={value.incomeRecipientMemberId ?? ''} onChange={e => set('incomeRecipientMemberId', e.target.value)} aria-label="Receptor de ingreso">
          <option value="">Receptor: todos</option>
          {memberList.map(m => <option key={m.id} value={m.id}>{m.name}</option>)}
        </select>
      )}
      {fields.includes('expenseBeneficiaryMemberId') && (
        <select value={value.expenseBeneficiaryMemberId ?? ''} onChange={e => set('expenseBeneficiaryMemberId', e.target.value)} aria-label="Beneficiario del gasto">
          <option value="">Beneficiario: todos</option>
          {memberList.map(m => <option key={m.id} value={m.id}>{m.name}</option>)}
        </select>
      )}
      {fields.includes('categoryId') && (
        <select value={value.categoryId ?? ''} onChange={e => set('categoryId', e.target.value)} aria-label="Categoría">
          <option value="">Categoría: todas</option>
          {categoryList.map(c => <option key={c.id} value={c.id}>{c.name}</option>)}
        </select>
      )}
      {fields.includes('genericArticleId') && (
        <select value={value.genericArticleId ?? ''} onChange={e => set('genericArticleId', e.target.value)} aria-label="Artículo genérico">
          <option value="">Artículo: todos</option>
          {articleList.map(a => <option key={a.id} value={a.id}>{a.name}</option>)}
        </select>
      )}
      {fields.includes('productText') && (
        <input
          type="text"
          placeholder="Producto/descripción"
          value={value.productText ?? ''}
          onChange={e => set('productText', e.target.value)}
          aria-label="Producto o descripción original"
        />
      )}
      {fields.includes('providerId') && (
        <select value={value.providerId ?? ''} onChange={e => set('providerId', e.target.value)} aria-label="Establecimiento">
          <option value="">Establecimiento: todos</option>
          {providerList.map(p => <option key={p.id} value={p.id}>{p.name}</option>)}
        </select>
      )}
      {fields.includes('locationId') && (
        <select value={value.locationId ?? ''} onChange={e => set('locationId', e.target.value)} aria-label="Ubicación">
          <option value="">Ubicación: todas</option>
          {locationList.map(l => <option key={l.id} value={l.id}>{l.name}</option>)}
        </select>
      )}
      {fields.includes('establishmentType') && (
        <select value={value.establishmentType ?? ''} onChange={e => set('establishmentType', e.target.value)} aria-label="Tipo de establecimiento">
          <option value="">Tipo de establecimiento: todos</option>
          {establishmentTypes.map(t => <option key={t} value={t}>{t}</option>)}
        </select>
      )}
      {fields.includes('accountId') && (
        <select value={value.accountId ?? ''} onChange={e => set('accountId', e.target.value)} aria-label="Cuenta">
          <option value="">Cuenta: todas</option>
          {accountList.map(a => <option key={a.id} value={a.id}>{a.alias ?? a.accountNumber ?? `Cuenta ${a.id}`}</option>)}
        </select>
      )}
      {fields.includes('origin') && (
        <select value={value.origin ?? ''} onChange={e => set('origin', e.target.value)} aria-label="Origen">
          <option value="">Origen: todos</option>
          <option value="Manual">Manual</option>
          <option value="Telegram">Telegram</option>
          <option value="Web">Foto</option>
          <option value="BankStatement">Extracto bancario</option>
        </select>
      )}
      {fields.includes('validationStatus') && (
        <select value={value.validationStatus ?? ''} onChange={e => set('validationStatus', e.target.value)} aria-label="Estado de validación">
          <option value="">Validación: todas</option>
          <option value="Pending">Pendiente</option>
          <option value="Valid">Válido</option>
          <option value="Invalid">Inválido</option>
          <option value="NeedsReview">Necesita revisión</option>
        </select>
      )}
      {fields.includes('reconciliationStatus') && (
        <select value={value.reconciliationStatus ?? ''} onChange={e => set('reconciliationStatus', e.target.value)} aria-label="Estado de conciliación">
          <option value="">Conciliación: todas</option>
          <option value="Reconciled">Conciliado</option>
          <option value="Unreconciled">Sin conciliar</option>
        </select>
      )}
      {fields.includes('groupBy') && (
        <select value={value.groupBy ?? 'Month'} onChange={e => set('groupBy', e.target.value)} aria-label="Agrupación temporal">
          <option value="Day">Diaria</option>
          <option value="Week">Semanal</option>
          <option value="Month">Mensual</option>
          <option value="Year">Anual</option>
        </select>
      )}

      {activeCount > 0 && (
        <button type="button" className="btn btn-sm btn-secondary report-filter-reset" onClick={onReset}>
          Restablecer filtros ({activeCount})
        </button>
      )}
    </div>
  );
}
