import { useSearchParams } from 'react-router-dom';
import type { ReportFilterParams } from '../api/types';

const NUMERIC_KEYS = new Set<keyof ReportFilterParams>([
  'genericArticleId',
  'payerMemberId',
  'incomeRecipientMemberId',
  'expenseBeneficiaryMemberId',
  'categoryId',
  'providerId',
  'locationId',
  'accountId',
]);

// specs/041-common-report-filters (US1, FR-002/FR-005): la URL es la única fuente de verdad de
// los filtros — persiste al navegar entre informes compatibles dentro de la misma sesión
// (FR-005), pero un `fromDate`/`toDate` ausente de la URL siempre vuelve al mes actual (FR-002,
// nunca se recuerda entre visitas: una visita nueva no trae esos parámetros en la URL).
export function useReportFilters(): [ReportFilterParams, (next: ReportFilterParams) => void, () => void] {
  const [searchParams, setSearchParams] = useSearchParams();

  const filters: ReportFilterParams = {};
  for (const [key, raw] of searchParams.entries()) {
    const k = key as keyof ReportFilterParams;
    (filters as Record<string, unknown>)[k] = NUMERIC_KEYS.has(k) ? Number(raw) : raw;
  }

  const setFilters = (next: ReportFilterParams) => {
    const params = new URLSearchParams();
    for (const [k, v] of Object.entries(next)) {
      if (v === undefined || v === null || v === '') continue;
      params.set(k, String(v));
    }
    setSearchParams(params, { replace: true });
  };

  const resetAll = () => setSearchParams(new URLSearchParams(), { replace: true });

  return [filters, setFilters, resetAll];
}
